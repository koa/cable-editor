use patternfly_yew::prelude::{ActionGroup, Button, ButtonVariant};
use yew::{AttrValue, Callback, ChildrenWithProps, Html, Properties, function_component, html};

#[derive(Properties, PartialEq)]
pub struct SaveActionsProps {
    /// „Speichern“, for a new object „Anlegen“
    #[prop_or(AttrValue::Static("Speichern"))]
    pub label: AttrValue,
    /// Whether there are valid changes (docs/frontend-konventionen.md, section 5)
    pub can_save: bool,
    pub saving: bool,
    pub on_save: Callback<()>,
    /// The editor's other actions after it, e.g. „Port hinzufügen“ or „Löschen“
    #[prop_or_default]
    pub children: ChildrenWithProps<Button>,
}

/// The actions below an editor's content: „Speichern“ first, showing its progress while saving
/// (the content stays, in a `Saving`), then the others.
#[function_component]
pub fn SaveActions(props: &SaveActionsProps) -> Html {
    html! {
        <ActionGroup>
            <Button
                label={props.label.to_string()}
                variant={ButtonVariant::Primary}
                loading={props.saving}
                disabled={!props.can_save || props.saving}
                onclick={props.on_save.reform(|_| ())}
            />
            {for props.children.iter()}
        </ActionGroup>
    }
}

#[derive(Properties, PartialEq)]
pub struct SavingProps {
    pub saving: bool,
    pub children: Html,
}

/// An editor's content while it is saved: shown as it was, but not to be changed (`inert`), so
/// nothing is changed that the reload after saving would drop.
#[function_component]
pub fn Saving(props: &SavingProps) -> Html {
    html! {
        <div class="editor-content" inert={props.saving}>{props.children.clone()}</div>
    }
}
