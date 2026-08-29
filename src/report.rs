use crate::error::Result;
use crate::store::Conexus;

pub struct ReportHeader {
    pub project_name: String,
    pub logo_src: Option<String>,
}

pub trait ReportOutput {
    fn wrap(&self, title: &str, inner_html: &str) -> String;
}

impl ReportOutput for ReportHeader {
    fn wrap(&self, title: &str, inner_html: &str) -> String {
        let logo = match &self.logo_src {
            Some(src) => format!(
                "<img src=\"{}\" alt=\"{}\" style=\"height:36px;width:auto\">",
                escape(src),
                escape(&self.project_name)
            ),
            None => String::new(),
        };
        format!(
            r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>{title} - {project}</title>
<style>
body {{ font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background:#fff; color:#1e293b; margin:0; }}
.wrap {{ max-width: 880px; margin: 0 auto; padding: 32px 20px; }}
header {{ display:flex; align-items:center; gap:12px; margin-bottom:24px; border-bottom:1px solid #e2e8f0; padding-bottom:16px; }}
h1 {{ font-size:22px; margin:0; color:#0f172a; }}
table {{ width:100%; border-collapse:collapse; font-size:14px; }}
th {{ text-align:left; padding:8px 10px; background:#f8fafc; border-bottom:2px solid #e2e8f0; }}
td {{ padding:8px 10px; border-bottom:1px solid #f1f5f9; }}
.muted {{ color:#64748b; font-size:13px; }}
</style>
</head>
<body>
<div class="wrap">
<header>{logo}<div><h1>{title}</h1><div class="muted">{project}</div></div></header>
{inner}
</div>
</body>
</html>
"#,
            title = escape(title),
            project = escape(&self.project_name),
            logo = logo,
            inner = inner_html
        )
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

impl Conexus {
    pub fn terms_report_html(&self, system_id: &str, output: &impl ReportOutput) -> Result<String> {
        let system = self.get_system(system_id)?;
        let terms = self.list_terms(system_id)?;
        let mut rows = String::new();
        for term in terms {
            rows.push_str(&format!(
                "<tr><td>{}</td><td>{}</td></tr>",
                escape(&term.word),
                escape(&term.definition)
            ));
        }
        let inner = format!(
            "<p class=\"muted\">{} ({})</p><table><thead><tr><th>Word</th><th>Definition</th></tr></thead><tbody>{}</tbody></table>",
            escape(&system.knowledge_based_system_name),
            escape(&system.system_type),
            rows
        );
        Ok(output.wrap("Terms list", &inner))
    }

    pub fn overview_report_html(&self, output: &impl ReportOutput) -> Result<String> {
        let systems = self.list_systems()?;
        let mut rows = String::new();
        for system in systems {
            let status = self
                .lifecycle_name(&system.lifecycle_status_id)
                .unwrap_or_else(|_| "unknown".to_string());
            let count = self.list_terms(&system.id).map(|t| t.len()).unwrap_or(0);
            rows.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                escape(&system.id),
                escape(&system.knowledge_based_system_name),
                escape(&system.system_type),
                escape(&status),
                count
            ));
        }
        let inner = format!(
            "<table><thead><tr><th>Id</th><th>Name</th><th>Type</th><th>Lifecycle</th><th>Items</th></tr></thead><tbody>{}</tbody></table>",
            rows
        );
        Ok(output.wrap("Knowledge-based systems", &inner))
    }
}
