use crate::state::ToyKind;

#[derive(Debug, Clone, PartialEq)]
pub enum CommandAction {
    Remind { when: String, title: String },
    OpenTasks,
    ShowTime,
    WebSearch(String),
    Wiki(String),
    Weather(String),
    Calc { expr: String, result: f64 },
    PlayToy(ToyKind),
    PlayRandomToy,
    Prank,
    Teleport,
    Fly,
    OpenUrl(&'static str),
    Dance,
    Jump,
    Sleep,
    Power,
    Focus,
    Wave,
    ShowHelp,
    Empty,
}

pub fn evaluate_math(expression: &str) -> Result<f64, String> {
    let trimmed = expression.trim();
    if trimmed.is_empty() {
        return Err("empty expression".into());
    }
    let expr: meval::Expr = trimmed.parse().map_err(|e: meval::Error| e.to_string())?;
    let mut ctx = meval::Context::new();
    // Match Python's math.log (natural log) alongside standard trig/exp/sqrt/pi/e.
    ctx.func("log", f64::ln);
    ctx.func("sin", f64::sin);
    ctx.func("cos", f64::cos);
    ctx.func("tan", f64::tan);
    ctx.func("exp", f64::exp);
    ctx.func("sqrt", f64::sqrt);
    ctx.var("pi", std::f64::consts::PI);
    ctx.var("e", std::f64::consts::E);

    let val = expr.eval_with_context(ctx).map_err(|e| e.to_string())?;
    if !val.is_finite() {
        return Err("non-finite result".into());
    }
    Ok(val)
}

pub fn parse_command(input: &str) -> Result<CommandAction, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(CommandAction::Empty);
    }
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let word = parts.next().unwrap_or("").to_lowercase();
    let rest = parts.next().unwrap_or("").trim();

    match word.as_str() {
        "remind" | "فكرني" => {
            let mut rparts = rest.splitn(2, char::is_whitespace);
            let raw_when = rparts.next().unwrap_or("").trim();
            if raw_when.is_empty() {
                return Err("missing reminder time".into());
            }
            let title = rparts.next().unwrap_or("").trim();
            let when = if raw_when.replace('.', "").chars().all(|c| c.is_ascii_digit()) {
                format!("+{raw_when}")
            } else {
                raw_when.to_string()
            };
            Ok(CommandAction::Remind {
                when,
                title: if title.is_empty() {
                    "Reminder".to_string()
                } else {
                    title.to_string()
                },
            })
        }
        "tasks" | "مهام" => Ok(CommandAction::OpenTasks),
        "time" | "الساعة" => Ok(CommandAction::ShowTime),
        "search" | "دور" if !rest.is_empty() => Ok(CommandAction::WebSearch(rest.to_string())),
        "ask" | "wiki" | "اسأل" | "ويكي" if !rest.is_empty() => {
            Ok(CommandAction::Wiki(rest.to_string()))
        }
        "weather" | "الطقس" if !rest.is_empty() => Ok(CommandAction::Weather(rest.to_string())),
        "calc" | "احسب" if !rest.is_empty() => {
            let result = evaluate_math(rest)?;
            Ok(CommandAction::Calc {
                expr: rest.to_string(),
                result,
            })
        }
        "play" | "العب" => Ok(CommandAction::PlayRandomToy),
        "gun" | "مسدس" => Ok(CommandAction::Prank),
        "teleport" => Ok(CommandAction::Teleport),
        "fly" => Ok(CommandAction::Fly),
        "youtube" => Ok(CommandAction::OpenUrl("https://youtube.com")),
        "github" => Ok(CommandAction::OpenUrl("https://github.com")),
        "gmail" => Ok(CommandAction::OpenUrl("https://mail.google.com")),
        "dance" => Ok(CommandAction::Dance),
        "jump" => Ok(CommandAction::Jump),
        "sleep" => Ok(CommandAction::Sleep),
        "power" => Ok(CommandAction::Power),
        "focus" => Ok(CommandAction::Focus),
        "wave" => Ok(CommandAction::Wave),
        "help" | "مساعدة" => Ok(CommandAction::ShowHelp),
        other => {
            if let Some(toy) = ToyKind::from_command(other) {
                Ok(CommandAction::PlayToy(toy))
            } else {
                Ok(CommandAction::WebSearch(trimmed.to_string()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_evaluate_math() {
        assert!((evaluate_math("2^10").unwrap() - 1024.0).abs() < 1e-9);
        assert!((evaluate_math("2*(3+4)").unwrap() - 14.0).abs() < 1e-9);
        assert!((evaluate_math("sin(pi/2)").unwrap() - 1.0).abs() < 1e-9);
        assert!((evaluate_math("sqrt(16)").unwrap() - 4.0).abs() < 1e-9);
        assert!((evaluate_math("log(e)").unwrap() - 1.0).abs() < 1e-9);
        assert!(evaluate_math("2+*3").is_err());
        assert!(evaluate_math("1/0").is_err());
    }

    #[test]
    fn test_parse_commands_en_and_ar() {
        assert_eq!(
            parse_command("remind 10 drink water").unwrap(),
            CommandAction::Remind {
                when: "+10".into(),
                title: "drink water".into()
            }
        );
        assert_eq!(
            parse_command("فكرني 15 راجع الكود").unwrap(),
            CommandAction::Remind {
                when: "+15".into(),
                title: "راجع الكود".into()
            }
        );
        assert_eq!(parse_command("مهام").unwrap(), CommandAction::OpenTasks);
        assert_eq!(
            parse_command("الطقس Cairo").unwrap(),
            CommandAction::Weather("Cairo".into())
        );
        assert_eq!(
            parse_command("اسأل الذكاء الاصطناعي").unwrap(),
            CommandAction::Wiki("الذكاء الاصطناعي".into())
        );
        assert_eq!(
            parse_command("احسب 2^8").unwrap(),
            CommandAction::Calc {
                expr: "2^8".into(),
                result: 256.0
            }
        );
        assert_eq!(
            parse_command("football").unwrap(),
            CommandAction::PlayToy(ToyKind::Football)
        );
        assert_eq!(parse_command("مسدس").unwrap(), CommandAction::Prank);
    }
}
