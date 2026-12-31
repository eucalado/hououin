use amane::{Center, Pointer, Rectangle, Row, Service, Widget};

use super::label;
use crate::theme;
use crate::umbriel::{self, GAP, Workspace, Workspaces};

pub fn view() -> Rectangle {
    let workspaces = Workspaces::read();
    let width = workspaces.width();

    let area = Rectangle::new()
        .width(width)
        .height(24.0)
        .align_child(Center, Center);

    if workspaces.list.is_empty() {
        return area.child(label("sem Umbriel", 11.0).color(theme::muted()));
    }

    let mut chips: Vec<Box<dyn Widget>> = Vec::new();

    if workspaces.before {
        chips.push(Box::new(dots()));
    }

    chips.extend(workspaces.list.iter().map(|workspace| Box::new(chip(workspace)) as Box<dyn Widget>));

    if workspaces.after {
        chips.push(Box::new(dots()));
    }

    area.child(Row::new(chips).gap(GAP).align(Center))
}

// só o número: ativo azul, urgente vermelho, com janelas claro, vazio apagado
fn chip(workspace: &Workspace) -> Rectangle {
    let color = if workspace.active {
        theme::accent()
    } else if workspace.urgent {
        theme::urgent()
    } else if workspace.occupied {
        theme::text()
    } else {
        theme::muted()
    };

    let index = workspace.index;
    let output = workspace.output.clone();

    Rectangle::new()
        .width(workspace.width())
        .height(24.0)
        .cursor(Pointer)
        .on_click(move |_| {
            if crate::state::still() {
                umbriel::switch(index, output.clone());
            }
        })
        .align_child(Center, Center)
        .child(label(&workspace.label, 14.0).color(color))
}

// há mais workspaces do que cabem
fn dots() -> Rectangle {
    Rectangle::new()
        .width(18.0)
        .height(24.0)
        .align_child(Center, Center)
        .child(label("…", 14.0).color(theme::muted()))
}
