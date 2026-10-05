use crate::error::{ConexusError, Result};
use crate::models::{ConceptNode, TYPE_CONCEPT_SCHEME, TYPE_TERMS_LIST};
use crate::store::Conexus;
use serde::Serialize;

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
td {{ padding:8px 10px; border-bottom:1px solid #f1f5f9; overflow-wrap:break-word; }}
/* One word, or one id, is never split in half to make room for the column of
   writing beside it. */
td:first-child, th:first-child {{ white-space:nowrap; width:1%; }}
.muted {{ color:#64748b; font-size:13px; }}
.back {{ margin-left:auto; font-size:13px; color:#64748b; text-decoration:none; }}
.back:hover {{ color:#0a4c86; text-decoration:underline; }}
@media print {{ .back {{ display:none; }} }}
</style>
</head>
<body>
<div class="wrap">
<header>{logo}<div><h1>{title}</h1><div class="muted">{project}</div></div>
<a class="back" href="/">Back to {project}</a></header>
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

/// The body of a report with no page around it. The editor asks for this shape
/// so it can draw a report inside its own middle panel, with the left rail
/// still in place. One report body, two frames.
pub struct ReportFragment;

impl ReportOutput for ReportFragment {
    fn wrap(&self, _title: &str, inner_html: &str) -> String {
        inner_html.to_string()
    }
}

/// Where a report gets its numbers from.
#[derive(Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ReportScope {
    /// Covers the whole project. Address: /r/<report>.
    Project,
    /// Covers one knowledge system. Address: /k/<system>/r/<report>.
    System,
}

/// One report the server knows how to draw. To add a report, add an entry here
/// and a match arm in `report_html`. The editor reads this list at start up, so
/// a new report shows up in the left rail with no change to the page.
#[derive(Serialize, Clone)]
pub struct ReportInfo {
    pub id: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
    pub scope: ReportScope,
    /// Lucide icon name the editor draws beside the report.
    pub icon: &'static str,
    /// For a system report, the one type of knowledge system it is drawn for.
    /// The editor only offers it on systems of that type.
    pub system_type: Option<&'static str>,
}

pub const REPORTS: &[ReportInfo] = &[
    ReportInfo {
        id: "overview",
        title: "Knowledge-based systems",
        blurb: "Every knowledge system in this project, with its type, its status, and how many items it holds.",
        scope: ReportScope::Project,
        icon: "layers",
        system_type: None,
    },
    ReportInfo {
        id: "terms",
        title: "Terms list",
        blurb: "Every word in one knowledge system and the meaning the team agreed on.",
        scope: ReportScope::System,
        icon: "bookOpen",
        system_type: Some(TYPE_TERMS_LIST),
    },
    ReportInfo {
        id: "concepts",
        title: "Concept tree",
        blurb: "Every concept in one concept scheme, as an outline, with its level, its other names, and its definition.",
        scope: ReportScope::System,
        icon: "listTree",
        system_type: Some(TYPE_CONCEPT_SCHEME),
    },
];

pub fn find_report(id: &str) -> Option<&'static ReportInfo> {
    REPORTS.iter().find(|report| report.id == id)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

impl Conexus {
    /// Draw any report by name. `system_id` is needed for a system report and
    /// ignored by a project report.
    pub fn report_html(
        &self,
        report_id: &str,
        system_id: Option<&str>,
        output: &impl ReportOutput,
    ) -> Result<String> {
        let report = find_report(report_id).ok_or(ConexusError::NotFound)?;
        match report.scope {
            ReportScope::Project => self.overview_report_html(output),
            ReportScope::System => {
                let system_id = system_id.ok_or(ConexusError::NotFound)?;
                match report.id {
                    "concepts" => self.concepts_report_html(system_id, output),
                    _ => self.terms_report_html(system_id, output),
                }
            }
        }
    }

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
        // Say what the list is for before listing it. A reader who did not
        // write these words needs that line more than anybody.
        let about = if system.description.trim().is_empty() {
            String::new()
        } else {
            format!("<p>{}</p>", escape(&system.description))
        };
        let inner = format!(
            "<p class=\"muted\">{} ({})</p>{}<table><thead><tr><th>Word</th><th>Definition</th></tr></thead><tbody>{}</tbody></table>",
            escape(&system.knowledge_based_system_name),
            escape(&system.system_type),
            about,
            rows
        );
        Ok(output.wrap("Terms list", &inner))
    }

    /// How many items a system holds: terms on a terms list, concepts in a
    /// concept scheme.
    pub fn item_count(&self, system: &crate::models::KnowledgeBasedSystem) -> usize {
        if system.system_type == TYPE_CONCEPT_SCHEME {
            self.list_concepts(&system.id).map(|c| c.len()).unwrap_or(0)
        } else {
            self.list_terms(&system.id).map(|t| t.len()).unwrap_or(0)
        }
    }

    /// The concept tree as an outline. Each row is indented by how deep it
    /// sits, and a concept with no definition says so, because a gap a reader
    /// can see is a gap somebody will fill.
    pub fn concepts_report_html(&self, system_id: &str, output: &impl ReportOutput) -> Result<String> {
        let system = self.get_system(system_id)?;
        let tree = self.concept_tree(system_id)?;
        let mut rows = String::new();
        let mut missing = 0usize;
        let mut total = 0usize;
        fn draw(nodes: &[ConceptNode], rows: &mut String, missing: &mut usize, total: &mut usize) {
            for node in nodes {
                *total += 1;
                let concept = &node.concept;
                let level = node.level.clone().unwrap_or_else(|| format!("Level {}", node.depth));
                let also = if concept.alt_labels.is_empty() {
                    String::new()
                } else {
                    format!(
                        "<div class=\"muted\">Also: {}</div>",
                        escape(&concept.alt_labels.join(", "))
                    )
                };
                let definition = if concept.definition.trim().is_empty() {
                    *missing += 1;
                    "<span class=\"muted\">No definition yet.</span>".to_string()
                } else {
                    escape(&concept.definition)
                };
                rows.push_str(&format!(
                    "<tr><td style=\"padding-left:{}px\"><b>{}</b>{}</td><td>{}</td><td>{}</td></tr>",
                    10 + (node.depth - 1) * 22,
                    escape(&concept.pref_label),
                    also,
                    escape(&level),
                    definition
                ));
                draw(&node.narrower, rows, missing, total);
            }
        }
        draw(&tree, &mut rows, &mut missing, &mut total);
        let about = if system.description.trim().is_empty() {
            String::new()
        } else {
            format!("<p>{}</p>", escape(&system.description))
        };
        let levels = if system.levels.is_empty() {
            String::new()
        } else {
            format!(
                "<p class=\"muted\">Levels, top first: {}.</p>",
                escape(&system.levels.join(", "))
            )
        };
        let gaps = if missing == 0 {
            String::new()
        } else {
            format!(
                "<p class=\"muted\">{missing} of {total} concepts have no definition yet.</p>"
            )
        };
        let inner = format!(
            "<p class=\"muted\">{} ({})</p>{}{}{}<table><thead><tr><th>Concept</th><th>Level</th><th>Definition</th></tr></thead><tbody>{}</tbody></table>",
            escape(&system.knowledge_based_system_name),
            escape(&system.system_type),
            about,
            levels,
            gaps,
            rows
        );
        Ok(output.wrap("Concept tree", &inner))
    }

    pub fn overview_report_html(&self, output: &impl ReportOutput) -> Result<String> {
        let systems = self.list_systems()?;
        let mut rows = String::new();
        for system in systems {
            let status = self
                .lifecycle_name(&system.lifecycle_status_id)
                .unwrap_or_else(|_| "unknown".to_string());
            let count = self.item_count(&system);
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
