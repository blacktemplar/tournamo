//! The choice of how a competition is played, by a template or own phases, and the template its
//! phases were set up by.

use dioxus::prelude::*;
use tournament_app::{
    i18n::{PluginText, capitalized, sentence},
    session::Session,
};

use super::set_up::{Played, SetUp, choose};
use crate::{
    competition::Ctx,
    i18n::{collation_key, t},
};

/// The choice of how the competition is played, templates first, in the order of their labels in
/// the language shown, and own phases last; the form of the phases of what is chosen opens below
/// it.
#[component]
pub fn HowPlayed() -> Element {
    let ctx = use_context::<Ctx>();
    let set_up = use_context::<SetUp>();
    let shown = set_up.open().and_then(|open| open.played);
    let tr = ctx.translator.read();
    let mut templates: Vec<_> = Session::templates()
        .into_iter()
        .map(|template| {
            let label = capitalized(&tr.plugin(template.id, PluginText::Label, template.label));
            (label, template)
        })
        .collect();
    templates.sort_by_cached_key(|(label, _)| collation_key(label));
    rsx! {
        fieldset { class: "how-played", disabled: !ctx.actions().add_phase,
            legend { {tr.get("how-played")} }
            for (label , template) in templates {
                div { key: "{template.id}", class: "choice",
                    label {
                        input {
                            r#type: "radio",
                            name: "how-played",
                            id: "template-{template.id.replace(\"::\", \"-\")}",
                            checked: shown == Some(Played::Template(template.id)),
                            aria_describedby: template
                                .description
                                .is_some()
                                .then(|| format!("about-{}", template.id.replace("::", "-"))),
                            onchange: move |_| choose(ctx, set_up, Played::Template(template.id)),
                        }
                        " "
                        {label}
                    }
                    if let Some(description) = template.description {
                        p {
                            class: "hint",
                            id: "about-{template.id.replace(\"::\", \"-\")}",
                            {
                                sentence(
                                    &tr.plugin(template.id, PluginText::Description, description),
                                )
                            }
                        }
                    }
                }
            }
            div { class: "choice",
                label {
                    input {
                        r#type: "radio",
                        name: "how-played",
                        id: "own-phases",
                        checked: shown == Some(Played::OwnPhases),
                        onchange: move |_| choose(ctx, set_up, Played::OwnPhases),
                    }
                    " "
                    {tr.get("own-phases")}
                }
            }
        }
    }
}

/// The template the phases were added by, with the phases added besides and those of it removed,
/// if they were added by one.
#[component]
pub fn BasedOn() -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let Some(based_on) = ctx.session.read().based_on(&tr) else {
        return rsx! {};
    };
    let template = capitalized(&tr.plugin(
        based_on.template.id,
        PluginText::Label,
        based_on.template.label,
    ));
    let added = based_on
        .added
        .iter()
        .map(|name| tr.phase_name(name))
        .collect::<Vec<_>>()
        .join(", ");
    let removed = based_on
        .removed
        .iter()
        .map(|phase| match &phase.name {
            Some(name) => name.clone(),
            None => t!(tr, "template-phase-number", number = phase.number),
        })
        .collect::<Vec<_>>()
        .join(", ");
    rsx! {
        p { id: "based-on", {t!(tr, "based-on", template = template)} }
        if !added.is_empty() {
            p { class: "hint", id: "added-to-template",
                {t!(tr, "added-to-template", phases = added)}
            }
        }
        if !removed.is_empty() {
            p { class: "hint", id: "removed-from-template",
                {t!(tr, "removed-from-template", phases = removed)}
            }
        }
    }
}
