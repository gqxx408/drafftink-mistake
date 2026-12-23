//! M0 冒烟 CLI：验证 core + infra 的真实链路，不承载任何业务逻辑。

use std::{
    path::{Path, PathBuf},
    str::FromStr,
};

use chrono::{Duration, Utc};
use clap::{Parser, Subcommand};
use mistaka_core::model::{ErrorKind, Grade, MistakeFilter, MistakeInput, StatsRange, Subject};
use mistaka_infra_sqlite::{open_core, SqliteRepo};

#[derive(Parser)]
#[command(name = "mistaka", version, about = "Mistaka 错题管理内核冒烟工具")]
struct Cli {
    /// 数据目录，默认 ./mistaka-data；也可用 MISTAKA_DATA_DIR
    #[arg(long, env = "MISTAKA_DATA_DIR", default_value = "./mistaka-data")]
    data_dir: PathBuf,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 执行迁移（可重复调用）
    Init,
    /// 新建错题
    Create {
        #[arg(long)]
        subject: String,
        #[arg(long)]
        title: String,
        #[arg(long)]
        stem: String,
        #[arg(long, default_value = "")]
        my_answer: String,
        #[arg(long, default_value = "")]
        correct_answer: String,
        #[arg(long, default_value = "")]
        analysis: String,
        #[arg(long, default_value = "unknown")]
        kind: String,
        #[arg(long, default_value_t = 3)]
        difficulty: u8,
        #[arg(long, value_delimiter = ',')]
        tags: Vec<String>,
    },
    /// 今日待复习
    Due,
    /// 错题本
    List {
        #[arg(long)]
        tag: Option<String>,
        #[arg(long)]
        keyword: Option<String>,
        #[arg(long)]
        starred: bool,
    },
    /// 提交重做判分
    Grade {
        id: String,
        grade: String,
        #[arg(long, default_value_t = 0)]
        elapsed_ms: u32,
    },
    /// 统计（最近 N 天）
    Stats {
        #[arg(long, default_value_t = 90)]
        days: i64,
    },
    /// 导出
    Export {
        #[arg(long, value_parser = ["json", "csv"], default_value = "json")]
        format: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// 备份数据库到指定文件
    Backup { to: PathBuf },
}

fn data_paths(data_dir: &Path) -> (PathBuf, PathBuf) {
    (data_dir.join("mistaka.db"), data_dir.to_path_buf())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let (db_path, dir) = data_paths(&cli.data_dir);
    std::fs::create_dir_all(&dir)?;

    match cli.command {
        Commands::Init => {
            let conn = mistaka_infra_sqlite::db::open_connection(&db_path)?;
            mistaka_infra_sqlite::db::migrate(&conn)?;
            println!("migrations ok: {}", db_path.display());
        }
        Commands::Create {
            subject,
            title,
            stem,
            my_answer,
            correct_answer,
            analysis,
            kind,
            difficulty,
            tags,
        } => {
            let core = open_core(&db_path, &dir)?;
            let input = MistakeInput {
                subject: Subject::from_str(&subject)?,
                title,
                stem,
                my_answer,
                correct_answer,
                analysis,
                error_kind: ErrorKind::from_str(&kind)?,
                difficulty,
                tags,
                knowledge_point_ids: vec![],
            };
            let m = core.create(input, vec![])?;
            println!("{}", serde_json::to_string_pretty(&m)?);
        }
        Commands::Due => {
            let core = open_core(&db_path, &dir)?;
            let list = core.list_due()?;
            println!("{}", serde_json::to_string_pretty(&list)?);
        }
        Commands::List {
            tag,
            keyword,
            starred,
        } => {
            let core = open_core(&db_path, &dir)?;
            let list = core.list(&MistakeFilter {
                subject: None,
                tag,
                knowledge_point_id: None,
                starred_only: starred,
                keyword,
            })?;
            println!("{}", serde_json::to_string_pretty(&list)?);
        }
        Commands::Grade {
            id,
            grade,
            elapsed_ms,
        } => {
            let core = open_core(&db_path, &dir)?;
            let state = core.submit_review(
                uuid::Uuid::parse_str(&id)?,
                Grade::from_str(&grade)?,
                elapsed_ms,
            )?;
            println!("{}", serde_json::to_string_pretty(&state)?);
        }
        Commands::Stats { days } => {
            let core = open_core(&db_path, &dir)?;
            let now = Utc::now();
            let stats = core.stats(StatsRange {
                from: now - Duration::days(days),
                to: now,
            })?;
            println!("{}", serde_json::to_string_pretty(&stats)?);
        }
        Commands::Export { format, out } => {
            let core = open_core(&db_path, &dir)?;
            let content = if format == "csv" {
                core.export_csv()?
            } else {
                core.export_json()?
            };
            if let Some(path) = out {
                std::fs::write(&path, content)?;
                println!("exported to {}", path.display());
            } else {
                print!("{content}");
            }
        }
        Commands::Backup { to } => {
            let repo = SqliteRepo::open(&db_path)?;
            repo.backup_to(&to)?;
            println!("backup ok: {}", to.display());
        }
    }
    Ok(())
}
