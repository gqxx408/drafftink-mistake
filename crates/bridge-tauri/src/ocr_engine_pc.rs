//! PC OCR 引擎：只在 Tauri 宿主执行，core 永远看不到图像与平台库。
//! 默认 feature 不编译 OCR 引擎；`ocr-ocrs` 使用纯 Rust ocrs-cjk + RTen/ONNX，
//! 模型文件由 scripts/download-ocr-models.sh 预置到资源目录，构建期零下载。

use std::path::Path;

use mistaka_core::{AppError, Result};

#[cfg(feature = "ocr-ocrs")]
use std::sync::OnceLock;

/// 资源目录内的模型文件名；与 tauri.conf.json 的 resources 映射一致。
pub const DETECTION_MODEL: &str = "models/text-detection.onnx";
pub const RECOGNITION_MODEL: &str = "models/text-recognition.onnx";
pub const ALPHABET_FILE: &str = "models/alphabet.txt";

/// 预处理后的图像：长边 ≤ 2000、RGB，EXIF 旋正由上层完成（O4）。
pub struct PreparedImage {
    pub width: i32,
    pub height: i32,
    pub rgb: Vec<u8>,
}

/// 宿主侧识别结果：只有纯文本与置信度，不含平台类型。
pub struct Recognized {
    pub raw_text: String,
    pub confidence: f32,
}

/// 解码为 RGB 并按长边 2000 降采样（文档 §10.1），原图不覆盖。
pub fn decode_and_downscale(bytes: &[u8]) -> Result<PreparedImage> {
    #[cfg(feature = "ocr-ocrs")]
    {
        use image::GenericImageView;
        let img = image::load_from_memory(bytes)
            .map_err(|e| AppError::ImageDecodeFailed(e.to_string()))?;
        let (w, h) = img.dimensions();
        let scale = if w.max(h) > 2000 {
            2000.0 / w.max(h) as f32
        } else {
            1.0
        };
        let nw = ((w as f32 * scale).round() as u32).max(1);
        let nh = ((h as f32 * scale).round() as u32).max(1);
        let rgb = img
            .resize(nw, nh, image::imageops::FilterType::Lanczos3)
            .to_rgb8()
            .into_raw();
        Ok(PreparedImage {
            width: nw as i32,
            height: nh as i32,
            rgb,
        })
    }
    #[cfg(not(feature = "ocr-ocrs"))]
    {
        let _ = bytes;
        Err(AppError::OcrEngineUnavailable)
    }
}

#[cfg(feature = "ocr-ocrs")]
static ENGINE: OnceLock<ocrs_cjk::OcrEngine> = OnceLock::new();

#[cfg(feature = "ocr-ocrs")]
fn engine(resource_dir: &Path) -> Result<&'static ocrs_cjk::OcrEngine> {
    if let Some(engine) = ENGINE.get() {
        return Ok(engine);
    }
    let det_path = resource_dir.join(DETECTION_MODEL);
    let rec_path = resource_dir.join(RECOGNITION_MODEL);
    let alphabet_path = resource_dir.join(ALPHABET_FILE);
    for path in [&det_path, &rec_path, &alphabet_path] {
        if !path.is_file() {
            return Err(AppError::OcrModelNotPacked(format!(
                "缺少 OCR 模型文件: {}",
                path.display()
            )));
        }
    }
    let detection = rten::Model::load_file(&det_path)
        .map_err(|e| AppError::OcrModelNotPacked(format!("检测模型加载失败: {e}")))?;
    let recognition = rten::Model::load_file(&rec_path)
        .map_err(|e| AppError::OcrModelNotPacked(format!("识别模型加载失败: {e}")))?;
    let alphabet = std::fs::read_to_string(&alphabet_path)
        .map_err(|e| AppError::OcrModelNotPacked(format!("字符集读取失败: {e}")))?;
    let built = ocrs_cjk::OcrEngine::new(ocrs_cjk::OcrEngineParams {
        detection_model: Some(detection),
        recognition_model: Some(recognition),
        alphabet: Some(alphabet),
        ..Default::default()
    })
    .map_err(|e| {
        AppError::OcrModelNotPacked(format!(
            "OCR 引擎初始化失败: {e}; 模型目录: {}",
            resource_dir.display()
        ))
    })?;
    let _ = ENGINE.set(built);
    Ok(ENGINE.get().expect("engine just set"))
}

/// 模型自检：缺文件时返回 OcrModelNotPacked，UI 引导手动录入。
pub fn self_check(resource_dir: &Path, _lang: &str) -> Result<()> {
    #[cfg(feature = "ocr-ocrs")]
    {
        engine(resource_dir)?;
        Ok(())
    }
    #[cfg(not(feature = "ocr-ocrs"))]
    {
        let _ = resource_dir;
        Err(AppError::OcrEngineUnavailable)
    }
}

/// 执行识别。`lang` 当前只作为契约字段，CJK 模型固定中文+拉丁。
pub fn recognize(image: &PreparedImage, lang: &str, resource_dir: &Path) -> Result<Recognized> {
    #[cfg(feature = "ocr-ocrs")]
    {
        use ocrs_cjk::{ImageSource, TextItem};
        let engine = engine(resource_dir)?;
        let source = ImageSource::from_bytes(&image.rgb, (image.width as u32, image.height as u32))
            .map_err(|e| AppError::ImageDecodeFailed(e.to_string()))?;
        let input = engine
            .prepare_input(source)
            .map_err(|e| AppError::ImageDecodeFailed(format!("OCR 输入准备失败: {e}")))?;
        let words = engine
            .detect_words(&input)
            .map_err(|e| AppError::Io(format!("OCR 文本检测失败: {e}")))?;
        let lines = engine.find_text_lines(&input, &words);
        let recognized = engine
            .recognize_text(&input, &lines)
            .map_err(|e| AppError::Io(format!("OCR 文本识别失败: {e}")))?;
        let mut text = String::new();
        let mut conf_sum = 0.0f32;
        let mut count = 0usize;
        for line in recognized.into_iter().flatten() {
            let line_text = line.to_string();
            if line_text.len() < 2 {
                continue;
            }
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&line_text);
            conf_sum += line.confidence();
            count += 1;
        }
        let confidence = if count == 0 {
            0.0
        } else {
            (conf_sum / count as f32).clamp(0.0, 1.0)
        };
        let _ = lang;
        Ok(Recognized {
            raw_text: text,
            confidence,
        })
    }
    #[cfg(not(feature = "ocr-ocrs"))]
    {
        let _ = (image, lang, resource_dir);
        Err(AppError::OcrEngineUnavailable)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn default_feature_reports_engine_unavailable() {
        #[cfg(not(feature = "ocr-ocrs"))]
        {
            use super::*;
            assert!(matches!(
                self_check(Path::new("unused"), "chi_sim+eng"),
                Err(AppError::OcrEngineUnavailable)
            ));
            assert!(matches!(
                decode_and_downscale(&[0, 1, 2]),
                Err(AppError::OcrEngineUnavailable)
            ));
        }
    }

    #[test]
    fn packed_models_initialize() {
        #[cfg(feature = "ocr-ocrs")]
        {
            use super::*;
            let resource_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../apps/desktop/src-tauri/resources");
            self_check(&resource_dir, "chi_sim+eng").expect("随包模型应能初始化");
            let alphabet =
                std::fs::read_to_string(resource_dir.join(ALPHABET_FILE)).expect("字符集应可读");
            assert_eq!(
                alphabet.chars().count(),
                18384,
                "PP-OCRv5 的 ocrs-cjk alphabet 必须是 18384 字符（含末尾空格）"
            );
        }
    }

    /// 设置 MISTAKA_OCR_TEST_IMAGE 后用真实图片跑一次完整识别，便于定位推理阶段错误。
    #[test]
    fn recognize_sample_image_when_env_set() {
        #[cfg(feature = "ocr-ocrs")]
        {
            use super::*;
            let Ok(image_path) = std::env::var("MISTAKA_OCR_TEST_IMAGE") else {
                return;
            };
            let bytes = std::fs::read(&image_path).expect("读取测试图片失败");
            let prepared = decode_and_downscale(&bytes).expect("图片解码失败");
            let resource_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../apps/desktop/src-tauri/resources");
            let result = recognize(&prepared, "chi_sim+eng", &resource_dir);
            match result {
                Ok(recognized) => println!(
                    "OCR OK: confidence={}, text={}",
                    recognized.confidence, recognized.raw_text
                ),
                Err(error) => panic!("OCR 识别失败: {error:?}"),
            }
        }
    }
}
