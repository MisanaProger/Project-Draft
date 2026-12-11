//! pd-check — проверка решений встроенных заданий Project Draft без интерфейса.
//! Для ИИ-агентов, скриптов и проверки домашних работ.
//!
//! ```text
//! pd-check list                              задания: id, тема, название, условие (JSON)
//! pd-check task  <id> [-v N]                 исходные данные варианта: сцена JSON и ссылка
//! pd-check check <id> [-v N] <scene.json|->  отчёт о решении (JSON); код выхода 0 — решено, 1 — нет
//! pd-check prompt <id> [-v N] <scene.json|-> вопрос ИИ-репетитору по решению (текст)
//! ```
//!
//! Сцена — файл `.json` из приложения («Файл → Сохранить сцену») или
//! `window.projectDraft.getScene()`; `-` — стандартный ввод.

use pd_core::scene::Scene;
use pd_core::tasks::{TASKS, TOPICS, Task, report, task_by_id, tutor_prompt, variant};
use serde_json::json;
use std::io::Read;
use std::process::ExitCode;

const SITE: &str = "https://misanaproger.github.io/Project-Draft/";

const USAGE: &str = "pd-check — проверка решений заданий Project Draft

  pd-check list                               список заданий (JSON)
  pd-check task   <id> [-v N]                 исходные данные варианта N: сцена и ссылка (JSON)
  pd-check check  <id> [-v N] <scene.json|->  отчёт о решении (JSON); код выхода 0 — решено, 1 — нет
  pd-check prompt <id> [-v N] <scene.json|->  вопрос ИИ-репетитору по решению (текст)

Сцена — файл .json из приложения или window.projectDraft.getScene(); «-» — стандартный ввод.";

struct Args {
    task: &'static Task,
    variant: u32,
    file: Option<String>,
}

fn parse(rest: &[String], need_file: bool) -> Result<Args, String> {
    let mut id = None;
    let mut variant = 0;
    let mut file = None;
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-v" | "--variant" => {
                let v = it.next().ok_or("после -v нужен номер варианта")?;
                variant = v.parse().map_err(|_| format!("номер варианта — целое число, а не «{v}»"))?;
            }
            _ if id.is_none() => id = Some(a.clone()),
            _ if file.is_none() => file = Some(a.clone()),
            _ => return Err(format!("лишний аргумент «{a}»")),
        }
    }
    let id = id.ok_or("не указан id задания (pd-check list — список)")?;
    let task = task_by_id(&id).ok_or_else(|| format!("нет задания «{id}» (pd-check list — список)"))?;
    if need_file && file.is_none() {
        return Err("не указан файл сцены (или «-» для стандартного ввода)".into());
    }
    Ok(Args { task, variant, file })
}

fn read_scene(path: &str) -> Result<Scene, String> {
    let text = if path == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map_err(|e| format!("стандартный ввод: {e}"))?;
        s
    } else {
        std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?
    };
    Scene::from_json(&text).map_err(|e| format!("{path}: {e}"))
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    let Some(cmd) = args.first() else {
        println!("{USAGE}");
        return Ok(ExitCode::SUCCESS);
    };
    let rest = &args[1..];
    match cmd.as_str() {
        "list" => {
            let list: Vec<_> =
                TASKS.iter().map(|t| json!({ "id": t.id, "topic": TOPICS[t.topic], "title": t.title, "text": t.text })).collect();
            println!("{}", serde_json::to_string_pretty(&list).unwrap_or_default());
        }
        "task" => {
            let a = parse(rest, false)?;
            let s = variant(a.task, a.variant);
            let out = json!({
                "id": a.task.id,
                "title": a.task.title,
                "text": a.task.text,
                "variant": a.variant,
                "link": format!("{SITE}#task={}&v={}", a.task.id, a.variant),
                "scene": s,
            });
            println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
        }
        "check" | "prompt" => {
            let a = parse(rest, true)?;
            let s = read_scene(a.file.as_deref().unwrap_or("-"))?;
            let r = report(a.task, a.variant, &s);
            if cmd == "prompt" {
                println!("{}", tutor_prompt(&r));
            } else {
                println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
            }
            if r["solved"] != true {
                return Ok(ExitCode::from(1));
            }
        }
        "-h" | "--help" | "help" => println!("{USAGE}"),
        other => return Err(format!("нет команды «{other}»\n\n{USAGE}")),
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("pd-check: {e}");
            ExitCode::from(2)
        }
    }
}
