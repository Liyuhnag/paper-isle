// Keep the source editable. A grid below a GFM table edits that exact block
// through the Editor so undo, conflict detection and saving have one history.
use crate::{ui::*, workspace::Ui};
use nsh_base::{
    AlertDialogInput, EditorBlock, EditorEdit, EditorPosition, EditorRange, alert_dialog,
};
use nsh_core::{
    element::desktop::{MenuItem, popup_menu},
    prelude::*,
};
use std::rc::Rc;

pub fn split(row: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut escaped = false;
    let row = row.trim().strip_prefix('|').unwrap_or(row.trim());
    let mut start = 0;
    for (i, c) in row.char_indices() {
        if c == '|' && !escaped {
            cells.push(row[start..i].trim().to_string());
            start = i + 1;
        }
        escaped = c == '\\' && !escaped;
    }
    if start < row.len() {
        cells.push(row[start..].trim().to_string());
    }
    cells
}

pub fn block(line: u32, raw: &str) -> Option<EditorBlock> {
    let table = raw.trim_end_matches('\n');
    let columns = split(table.lines().next()?).len();
    // Avoid large repeating controls, and leave nested or ragged tables to
    // the source editor rather than rewriting missing or extra cells.
    if columns == 0 || columns > 12 || table.len() > 16384 || table.starts_with([' ', '>', '\t']) {
        return None;
    }
    let mut n = 0;
    for row in table.lines() {
        n += 1;
        if n > 32 || split(row).len() != columns {
            return None;
        }
    }
    if n < 2 {
        return None;
    }
    Some(EditorBlock::new(
        format!("grid:{line}:{table}"),
        line + n - 1,
        px((n - 1) as f32 * 33. + 18.),
    ))
}

#[derive(Clone, Copy)]
enum Change {
    Cell,
    Row,
    Column,
    RemoveRow,
    RemoveColumn,
}
struct Grid {
    ui: Ui,
    first: u32,
    raw: String,
    cells: Vec<Vec<String>>,
}
impl Grid {
    fn apply(&self, op: Change, r: usize, c: usize, value: String) {
        let mut rows = self.cells.clone();
        match op {
            Change::Cell => rows[r][c] = value,
            Change::Row => rows.insert(
                if r == 0 { 2 } else { r + 1 },
                vec![String::new(); rows[0].len()],
            ),
            Change::Column => {
                for (n, row) in rows.iter_mut().enumerate() {
                    row.insert(c + 1, if n == 1 { "---".into() } else { String::new() });
                }
            }
            Change::RemoveRow => {
                if r < 2 {
                    return;
                }
                rows.remove(r);
            }
            Change::RemoveColumn => {
                if rows[0].len() == 1 {
                    return;
                }
                for row in &mut rows {
                    row.remove(c);
                }
            }
        }
        let updated = rows
            .into_iter()
            .map(|line| format!("| {} |", line.join(" | ")))
            .collect::<Vec<_>>()
            .join("\n");
        let last = self.first + self.cells.len() as u32 - 1;
        let end = self
            .raw
            .lines()
            .next_back()
            .unwrap_or_default()
            .encode_utf16()
            .count() as u32;
        self.ui.with_editor(|api| {
            let current = api.value();
            if !current
                .lines()
                .skip(self.first as usize)
                .take(self.cells.len())
                .eq(self.raw.lines())
            {
                self.ui.message("表格内容已变化，请重新选择单元格");
                return;
            }
            let range = EditorRange::new(
                EditorPosition::new(self.first, 0),
                EditorPosition::new(last, end),
            );
            api.edit(vec![EditorEdit::new(range, updated)]);
            api.focus();
        });
    }
    fn edit(self: &Rc<Self>, r: usize, c: usize) {
        let grid = self.clone();
        let file = self.ui.file.get_untracked();
        self.ui.task(async move {
            let answer = alert_dialog()
                .title("编辑单元格")
                .input(
                    AlertDialogInput::new()
                        .default_value(grid.cells[r][c].clone())
                        .select_text_on_focus(true),
                )
                .cancel("cancel", "取消")
                .action("ok", "应用")
                .show()
                .await?;
            if answer.action.as_deref() != Some("ok") || file != grid.ui.file.get_untracked() {
                return Ok(());
            }
            let value = answer.value.unwrap_or_default().to_string();
            let mut escaped = false;
            let mut out = String::new();
            for ch in value.replace(['\r', '\n'], " ").chars() {
                if !escaped && ch == '|' {
                    out.push('\\')
                }
                out.push(ch);
                escaped = ch == '\\' && !escaped;
            }
            if out != grid.cells[r][c] {
                grid.apply(Change::Cell, r, c, out)
            }
            Ok(())
        })
    }
    fn menu(self: &Rc<Self>, r: usize, c: usize) {
        let item = |title: &str, op| {
            let grid = self.clone();
            MenuItem::new(title).on_select(move || grid.apply(op, r, c, String::new()))
        };
        drop(popup_menu(vec![
            item("下方插入行", Change::Row),
            item("右侧插入列", Change::Column),
            MenuItem::separator(),
            item("删除行", Change::RemoveRow).disabled(r == 0),
            item("删除列", Change::RemoveColumn).disabled(self.cells[0].len() == 1),
        ]));
    }
}

pub fn activate(ui: Ui, info: &serde_json::Value) {
    let Some(raw) = info["raw"].as_str() else {
        return;
    };
    let first = info["line"].as_u64().unwrap_or_default() as u32;
    let r = info["row"].as_u64().unwrap_or_default() as usize;
    let c = info["column"].as_u64().unwrap_or_default() as usize;
    let grid = Rc::new(Grid {
        ui,
        first,
        raw: raw.to_string(),
        cells: raw.lines().map(split).collect(),
    });
    if grid.cells.get(r).is_some_and(|row| c < row.len()) {
        if info["menu"] == true {
            grid.menu(r, c)
        } else {
            grid.edit(r, c)
        }
    }
}
pub fn render(ui: Ui, source: &str) -> View {
    let Some((first, raw)) = source.split_once(':') else {
        return view();
    };
    let grid = Rc::new(Grid {
        ui,
        first: first.parse().unwrap_or_default(),
        raw: raw.to_owned(),
        cells: raw.lines().map(split).collect(),
    });
    let mut table = view()
        .border_1()
        .border_color(RULE)
        .rounded(px(6.))
        .overflow_hidden();
    for (r, line) in grid.cells.iter().enumerate() {
        if r == 1 {
            continue;
        }
        let mut band = row().gap(px(0.)).when(r == 0, |v| v.bg(WASH));
        for (c, value) in line.iter().enumerate() {
            let click = grid.clone();
            let context = grid.clone();
            band = band.child(
                action(value, move || click.edit(r, c))
                    .test_id(&format!("table-{}-{r}-{c}", grid.first))
                    .w(px(138.))
                    .h(px(33.))
                    .items_start()
                    .rounded_none()
                    .border_r_1()
                    .border_b_1()
                    .border_color(RULE)
                    .on_context_menu(move |_: &ContextMenuEvent| context.menu(r, c)),
            );
        }
        table = table.child(band);
    }
    view()
        .size_full()
        .child(scroll().horizontal().flex_1().child(view().child(table)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escaped_pipes_and_missing_outer_pipes() {
        assert_eq!(split(r"| 甲 | A\|B | |"), ["甲", r"A\|B", ""]);
        assert_eq!(split("甲 | 乙"), ["甲", "乙"]);
        assert!(block(1, "| 甲 | 乙 |\n|---|---|\n| 不完整 |").is_none());
        assert_eq!(block(1, "甲 | 乙\n---|---\n左 | 右\n").unwrap().line, 3);
    }
}
