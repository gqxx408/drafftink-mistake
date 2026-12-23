//! 纯个人学期报告 PDF 导出：由 Tauri 主进程纯 Rust 生成，路径来自原生保存对话框。

use std::{fs::File, io::BufWriter, path::PathBuf};

use mistaka_bridge_tauri::AppState;
use mistaka_core::PersonalReport;
use printpdf::{
    IndirectFontRef, Mm, PdfDocument, PdfDocumentReference, PdfLayerIndex, PdfPageIndex,
};
use tauri::{command, State};

const A4_W: f32 = 210.0;
const A4_H: f32 = 297.0;
const MARGIN: f32 = 18.0;
const BOTTOM: f32 = 22.0;

struct Cursor {
    doc: PdfDocumentReference,
    page: PdfPageIndex,
    layer: PdfLayerIndex,
    y: f32,
}

impl Cursor {
    fn new(doc: PdfDocumentReference, page: PdfPageIndex, layer: PdfLayerIndex) -> Self {
        Self {
            doc,
            page,
            layer,
            y: A4_H - MARGIN,
        }
    }

    fn next_page(&mut self) {
        let (page, layer) = self.doc.add_page(Mm(A4_W), Mm(A4_H), "content");
        self.page = page;
        self.layer = layer;
        self.y = A4_H - MARGIN;
    }

    fn line(&mut self, text: &str, size: f32, font: &IndirectFontRef, line_height: f32) {
        if self.y < BOTTOM {
            self.next_page();
        }
        let layer = self.doc.get_page(self.page).get_layer(self.layer);
        layer.use_text(text, size, Mm(MARGIN), Mm(self.y), font);
        self.y -= line_height;
    }

    fn wrapped(&mut self, text: &str, size: f32, font: &IndirectFontRef, max_chars: usize) {
        let mut rest = text;
        while !rest.is_empty() {
            let take = rest
                .char_indices()
                .nth(max_chars)
                .map(|(i, _)| i)
                .unwrap_or(rest.len());
            let (line, tail) = rest.split_at(take);
            self.line(line, size, font, 6.0);
            rest = tail;
        }
    }
}

fn font_path() -> Result<PathBuf, String> {
    if let Ok(custom) = std::env::var("MISTAKA_PDF_FONT") {
        let p = PathBuf::from(custom);
        if p.is_file() {
            return Ok(p);
        }
    }
    let candidates = [
        #[cfg(target_os = "windows")]
        "C:\\Windows\\Fonts\\simhei.ttf",
        #[cfg(target_os = "windows")]
        "C:\\Windows\\Fonts\\msyh.ttc",
        #[cfg(target_os = "macos")]
        "/System/Library/Fonts/PingFang.ttc",
        #[cfg(target_os = "macos")]
        "/System/Library/Fonts/STHeiti Light.ttc",
        #[cfg(target_os = "linux")]
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        #[cfg(target_os = "linux")]
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    ];
    for p in candidates {
        let path = PathBuf::from(p);
        if path.is_file() {
            return Ok(path);
        }
    }
    Err("未找到可用中文字体，请设置 MISTAKA_PDF_FONT 指向 .ttf/.otf/.ttc 字体文件".into())
}

fn write_report(report: &PersonalReport, target: &std::path::Path) -> Result<(), String> {
    let font_file = File::open(font_path()?).map_err(|e| format!("读取字体失败: {e}"))?;
    let (doc, page, layer) = PdfDocument::new(
        format!("个人学期报告 · {}", report.term_name),
        Mm(A4_W),
        Mm(A4_H),
        "content",
    );
    let font = doc
        .add_external_font(font_file)
        .map_err(|e| format!("嵌入中文字体失败: {e}"))?;
    let mut cur = Cursor::new(doc, page, layer);

    cur.line(
        &format!("个人学期报告 · {}", report.term_name),
        18.0,
        &font,
        12.0,
    );
    cur.line(
        &format!(
            "档案：{}    生成时间：{}",
            report.account_name,
            report.generated_at.format("%Y-%m-%d %H:%M")
        ),
        10.0,
        &font,
        9.0,
    );
    cur.line("", 8.0, &font, 4.0);

    cur.line("一、总览", 13.0, &font, 9.0);
    cur.line(
        &format!(
            "错题总数：{}    新题：{}    已掌握：{}    今日待复习：{}",
            report.total_mistakes, report.new_mistakes, report.mastered, report.due_today
        ),
        10.5,
        &font,
        7.0,
    );
    cur.line(
        &format!(
            "复习次数：{}    答对次数：{}    正确率：{:.1}%",
            report.review_count, report.correct_count, report.accuracy
        ),
        10.5,
        &font,
        7.0,
    );
    cur.line("", 8.0, &font, 3.0);

    cur.line("二、学科分布", 13.0, &font, 9.0);
    if report.by_subject.is_empty() {
        cur.line("暂无数据", 10.0, &font, 6.5);
    } else {
        for item in &report.by_subject {
            cur.line(
                &format!("{}：{} 题", item.label, item.count),
                10.0,
                &font,
                6.5,
            );
        }
    }
    cur.line("", 8.0, &font, 3.0);

    cur.line("三、错因分布", 13.0, &font, 9.0);
    if report.by_error_kind.is_empty() {
        cur.line("暂无数据", 10.0, &font, 6.5);
    } else {
        for item in &report.by_error_kind {
            cur.line(
                &format!("{}：{} 次", item.label, item.count),
                10.0,
                &font,
                6.5,
            );
        }
    }
    cur.line("", 8.0, &font, 3.0);

    cur.line("四、薄弱知识点 Top 10", 13.0, &font, 9.0);
    if report.weak_knowledge_points.is_empty() {
        cur.line("暂无知识点数据", 10.0, &font, 6.5);
    } else {
        for row in &report.weak_knowledge_points {
            cur.line(
                &format!(
                    "{}：掌握 {:.0}%（{}/{}）",
                    row.point.name, row.rate, row.mastered, row.count
                ),
                10.0,
                &font,
                6.5,
            );
        }
    }
    cur.line("", 8.0, &font, 3.0);

    cur.line("五、个人复习建议", 13.0, &font, 9.0);
    for (i, suggestion) in report.suggestions.iter().enumerate() {
        cur.wrapped(&format!("{}. {}", i + 1, suggestion), 10.0, &font, 42);
    }
    cur.line("", 8.0, &font, 3.0);

    cur.line("六、每周掌握趋势", 13.0, &font, 9.0);
    if report.weekly.is_empty() {
        cur.line("暂无复习记录", 10.0, &font, 6.5);
    } else {
        for point in &report.weekly {
            cur.line(
                &format!(
                    "{}：{:.0}%（{}/{}）",
                    point.week, point.rate, point.correct, point.reviews
                ),
                10.0,
                &font,
                6.5,
            );
        }
    }

    let mut writer =
        BufWriter::new(File::create(target).map_err(|e| format!("写入 PDF 失败: {e}"))?);
    cur.doc
        .save(&mut writer)
        .map_err(|e| format!("生成 PDF 失败: {e}"))?;
    Ok(())
}

#[command(rename_all = "camelCase")]
pub fn export_report_pdf(state: State<'_, AppState>, target: String) -> Result<(), String> {
    let report = state.core.personal_report().map_err(|e| e.to_string())?;
    write_report(&report, std::path::Path::new(&target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_path_returns_clear_error_when_missing() {
        // 不依赖具体机器上是否安装字体，仅保证错误消息可读。
        if let Err(err) = font_path() {
            assert!(err.contains("MISTAKA_PDF_FONT"));
        }
    }

    #[test]
    fn pdf_writes_file_when_font_available() {
        if font_path().is_err() {
            return;
        }
        let target =
            std::env::temp_dir().join(format!("mistaka-report-{}.pdf", uuid::Uuid::new_v4()));
        // 使用公开构建路径的真实报告，避免依赖 core 私有字段。
        let sample = mistaka_core::PersonalReport {
            account_name: "测试档案".into(),
            term_name: "2026 秋季".into(),
            generated_at: chrono::Utc::now(),
            total_mistakes: 2,
            new_mistakes: 1,
            mastered: 1,
            due_today: 1,
            review_count: 3,
            correct_count: 2,
            accuracy: 66.67,
            by_subject: vec![],
            by_error_kind: vec![],
            weak_knowledge_points: vec![],
            weekly: vec![],
            suggestions: vec!["继续复习".into()],
        };
        write_report(&sample, &target).expect("PDF 生成失败");
        assert!(std::fs::metadata(&target).unwrap().len() > 1000);
        let _ = std::fs::remove_file(&target);
    }
}
