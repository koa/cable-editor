use crate::util::get_backdrop;
use patternfly_yew::prelude::{
    ActionGroup, Backdrop, Backdropper, Bullseye, Button, ButtonType, ButtonVariant, Form, Modal,
    ModalVariant,
};
use web_sys::{MouseEvent, SubmitEvent};
use yew::{
    AttrValue, BaseComponent, Callback, Html, Properties, function_component, html, html::Scope,
};

/// The click handler of a delete button: asks in the page's backdrop and calls `on_confirm`
/// only when confirmed. `kind` is the kind of object ("Schacht"), `name` what it is called.
pub fn confirm_delete(
    scope: &Scope<impl BaseComponent>,
    kind: &'static str,
    name: &str,
    on_confirm: Callback<()>,
) -> Callback<MouseEvent> {
    let Some(backdropper) = get_backdrop(scope) else {
        return Callback::noop();
    };
    let name = AttrValue::from(name.to_string());
    Callback::from(move |_| {
        open_delete_confirmation(&backdropper, kind, name.clone(), on_confirm.clone());
    })
}

/// Like `confirm_delete`, for several objects at once: "<count> <kinds> werden gelöscht".
pub fn confirm_delete_all(
    scope: &Scope<impl BaseComponent>,
    kinds: &'static str,
    count: usize,
    on_confirm: Callback<()>,
) -> Callback<MouseEvent> {
    let Some(backdropper) = get_backdrop(scope) else {
        return Callback::noop();
    };
    let text = format!("{count} {kinds} werden gelöscht. Das lässt sich nicht rückgängig machen.");
    let confirmation = Confirmation::delete(kinds, text);
    Callback::from(move |_| {
        open_confirmation(&backdropper, confirmation.clone(), on_confirm.clone());
    })
}

/// Like `confirm_delete`, for a deletion started elsewhere, e.g. from a menu item.
pub fn ask_delete(
    scope: &Scope<impl BaseComponent>,
    kind: &'static str,
    name: &str,
    on_confirm: Callback<()>,
) {
    if let Some(backdropper) = get_backdrop(scope) {
        open_delete_confirmation(&backdropper, kind, name.to_string().into(), on_confirm);
    }
}

fn open_delete_confirmation(
    backdropper: &Backdropper,
    kind: &'static str,
    name: AttrValue,
    on_confirm: Callback<()>,
) {
    let text = format!("{kind} „{name}“ wird gelöscht. Das lässt sich nicht rückgängig machen.");
    open_confirmation(backdropper, Confirmation::delete(kind, text), on_confirm);
}

/// What a confirmation asks (docs/frontend-konventionen.md, section 1): the title repeats the
/// action's verb as a question („Planung abschliessen?“), the text says what happens, the
/// confirming button names the action („Abschliessen“, Danger), the other one „Abbrechen“.
#[derive(Debug, Clone, PartialEq)]
pub struct Confirmation {
    pub title: AttrValue,
    pub text: AttrValue,
    pub action: AttrValue,
    pub cancel: AttrValue,
}

impl Confirmation {
    pub fn new(
        title: impl Into<AttrValue>,
        text: impl Into<AttrValue>,
        action: impl Into<AttrValue>,
    ) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
            action: action.into(),
            cancel: AttrValue::Static("Abbrechen"),
        }
    }

    /// Deleting `kind`, e.g. "Schacht": „Schacht löschen?“, „Löschen“.
    fn delete(kind: &str, text: impl Into<AttrValue>) -> Self {
        Self::new(format!("{kind} löschen?"), text, "Löschen")
    }

    /// Another label for the button keeping things as they are, e.g. „Weiter bearbeiten“.
    pub fn with_cancel(self, cancel: impl Into<AttrValue>) -> Self {
        Self {
            cancel: cancel.into(),
            ..self
        }
    }
}

/// Asks in the page's backdrop and calls `on_confirm` only when confirmed, e.g. from a message
/// handler. A delete button takes `confirm_delete` instead.
pub fn ask(
    scope: &Scope<impl BaseComponent>,
    confirmation: Confirmation,
    on_confirm: Callback<()>,
) {
    if let Some(backdropper) = get_backdrop(scope) {
        open_confirmation(&backdropper, confirmation, on_confirm);
    }
}

/// Opens the confirmation in `backdropper`; either button closes it.
pub fn open_confirmation(
    backdropper: &Backdropper,
    confirmation: Confirmation,
    on_confirm: Callback<()>,
) {
    let on_confirm = {
        let backdropper = backdropper.clone();
        Callback::from(move |()| {
            backdropper.close();
            on_confirm.emit(());
        })
    };
    let on_cancel = {
        let backdropper = backdropper.clone();
        Callback::from(move |()| backdropper.close())
    };
    backdropper.open(Backdrop::new(html! {
        <ConfirmationDialog {confirmation} {on_confirm} {on_cancel}/>
    }));
}

#[derive(Debug, Clone, PartialEq, Properties)]
struct ConfirmationDialogProperties {
    confirmation: Confirmation,
    on_confirm: Callback<()>,
    on_cancel: Callback<()>,
}

#[function_component]
fn ConfirmationDialog(props: &ConfirmationDialogProperties) -> Html {
    let Confirmation {
        title,
        text,
        action,
        cancel,
    } = props.confirmation.clone();
    let footer = html! {
        <>
            <Button
                label={action.to_string()}
                onclick={props.on_confirm.reform(|_| ())}
                variant={ButtonVariant::Danger}
            />
            <Button
                label={cancel.to_string()}
                onclick={props.on_cancel.reform(|_| ())}
                variant={ButtonVariant::Link}
            />
        </>
    };
    html! {
        <Bullseye>
            <Modal
                title={title.to_string()}
                variant={ModalVariant::Small}
                {footer}
                onclose={props.on_cancel.reform(|_| ())}
            >
                <p>{text}</p>
            </Modal>
        </Bullseye>
    }
}

#[derive(Properties, PartialEq)]
pub struct FormDialogProps {
    pub title: AttrValue,
    /// The submitting button: „Anlegen“, „Speichern“ or what it does („Etikett drucken“)
    pub submit: AttrValue,
    /// Whether the input is valid and changed (docs/frontend-konventionen.md, section 5); Enter
    /// doesn't submit either without
    pub can_submit: bool,
    pub on_submit: Callback<()>,
    /// „Abbrechen“ and Esc
    pub on_cancel: Callback<()>,
    #[prop_or(ModalVariant::Medium)]
    pub variant: ModalVariant,
    /// The form's groups
    pub children: Html,
}

/// A dialog in the backdrop holding a form: Enter submits, „Abbrechen“ and Esc close it without
/// asking. It doesn't know the toaster (the backdrop is outside of it), so the page that opened it
/// reports success and failure.
#[function_component]
pub fn FormDialog(props: &FormDialogProps) -> Html {
    let onsubmit = {
        let (on_submit, can_submit) = (props.on_submit.clone(), props.can_submit);
        Callback::from(move |event: SubmitEvent| {
            event.prevent_default();
            if can_submit {
                on_submit.emit(());
            }
        })
    };
    let on_cancel = props.on_cancel.reform(|_| ());
    html! {
        <Bullseye>
            <Modal
                title={props.title.to_string()}
                variant={props.variant}
                onclose={props.on_cancel.reform(|_| ())}
            >
                <Form {onsubmit}>
                    {props.children.clone()}
                    <ActionGroup>
                        <Button
                            label={props.submit.to_string()}
                            variant={ButtonVariant::Primary}
                            r#type={ButtonType::Submit}
                            disabled={!props.can_submit}
                        />
                        <Button label="Abbrechen" variant={ButtonVariant::Link} onclick={on_cancel}/>
                    </ActionGroup>
                </Form>
            </Modal>
        </Bullseye>
    }
}
