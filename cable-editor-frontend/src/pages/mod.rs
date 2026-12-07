pub mod cabinet;
pub mod cabinet_type;
pub mod duct;
pub mod list_of_cables;
pub mod lkmap;
pub mod map;
pub mod netbox;
pub mod owner;
pub mod panel;
pub mod planning;
pub mod port_usage_issues;
pub mod router;
pub mod work_order;

use crate::components::load::Load;
use crate::components::{
    label_printer::PrinterStatusBar, recovery::Recovery, unsaved::UnsavedGuard, user::UserProvider,
};
use crate::{
    error::FrontendError,
    graphql::{
        anonymous::{AuthenticationData, AuthenticationQuery},
        query_anonymous,
    },
    pages::router::{AppRoute, RedirectToPlans},
};
use brady_web_sdk::BradyProvider;
use patternfly_yew::prelude::{
    Alert, AlertType, BackdropViewer, Bullseye, Button, ButtonVariant, Spinner, ToastViewer,
};
use yew::{
    Callback, Component, Context, ContextHandle, ContextProvider, Html, Properties,
    function_component, html, html::IntoPropValue, platform::spawn_local,
};
use yew_nested_router::{Router, Switch};
use yew_oauth2::{
    agent::{LoginOptions, OAuth2Operations},
    components::context::Agent,
    context::OAuth2Context,
    openid::{Client, OAuth2},
    prelude::Authenticated,
};

#[derive(Debug)]
pub struct App {
    oauth2_config: Load<AuthenticationData>,
}
#[derive(Debug)]
pub enum AppMessage {
    AuthenticationData(AuthenticationData),
    Error(FrontendError),
}

impl yew::Component for App {
    type Message = AppMessage;
    type Properties = ();
    fn create(_ctx: &Context<Self>) -> Self {
        Self {
            oauth2_config: Load::Pending,
        }
    }
    fn update(&mut self, _ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            AppMessage::AuthenticationData(config) => {
                self.oauth2_config = Load::Loaded(config);
                true
            }
            AppMessage::Error(e) => {
                self.oauth2_config = Load::Failed(e);
                true
            }
        }
    }

    fn view(&self, _ctx: &Context<Self>) -> Html {
        match &self.oauth2_config {
            Load::Failed(error) => {
                let error: Html = error.into_prop_value();
                html! {
                    <ContextProvider<Recovery> context={Recovery::Reload}>
                        <Bullseye><div class="app-error">{error}</div></Bullseye>
                    </ContextProvider<Recovery>>
                }
            }
            Load::Loaded(config) => html!(<MainOAuth2 config={config.clone()}/>),
            Load::Pending => html!(<Bullseye><Spinner/></Bullseye>),
        }
    }
    fn rendered(&mut self, ctx: &Context<Self>, first_render: bool) {
        if first_render {
            let scope = ctx.link().clone();
            spawn_local(async move {
                scope.send_message(match query_anonymous::<AuthenticationQuery, _>(()).await {
                    Ok(AuthenticationQuery { authentication }) => {
                        AppMessage::AuthenticationData(authentication)
                    }
                    Err(error) => AppMessage::Error(error),
                });
            });
        }
    }
}
#[derive(Properties, Clone, PartialEq, Debug)]
pub struct MainOAuth2Props {
    config: AuthenticationData,
}
#[function_component(MainOAuth2)]
pub fn main_oauth2(props: &MainOAuth2Props) -> Html {
    let oauth2_config = &props.config;
    let scopes = oauth2_config.scopes.clone();
    let login_options = login_options();
    html! {
     <OAuth2 config={oauth2_config.clone()} {scopes} {login_options}>
        // Above BackdropViewer, so dialogs can follow the printer status
        <BradyProvider>
            <BackdropViewer>
                <ToastViewer>
                    <Authenticated>
                        <UserProvider>
                            <UnsavedGuard>
                                <Router<AppRoute>>
                                    <Switch<AppRoute> render={AppRoute::content} default={html!(<RedirectToPlans/>)}/>
                                </Router<AppRoute>>
                            </UnsavedGuard>
                        </UserProvider>
                        <PrinterStatusBar/>
                    </Authenticated>
                    <Login/>
                </ToastViewer>
            </BackdropViewer>
        </BradyProvider>
      </OAuth2>
    }
}

/// The provider sends the user back to the app's root; the agent then hands over the address
/// the login started at, which is restored without a reload. Sent back to that address itself,
/// the agent would remove its whole query with the login's `code` and `state`, and with it the
/// state of the page a link shows (the part of the map, see `pages/router.rs` `MapState`).
fn login_options() -> Option<LoginOptions> {
    let origin = web_sys::window()?.location().origin().ok()?;
    let root = reqwest::Url::parse(&origin).ok()?;
    let restore = Callback::from(|url: String| {
        // The router isn't there yet (it is below `Authenticated`) and reads the address when it
        // starts. Not through the router's `History`: that would add its `popstate` listener
        // before `UnsavedGuard`'s, which then couldn't hold back the browser's back any more.
        let null = wasm_bindgen::JsValue::NULL;
        if let Err(error) = gloo_utils::history().replace_state_with_url(&null, "", Some(&url)) {
            log::warn!("Adresse nach dem Login nicht wiederhergestellt: {error:?}");
        }
    });
    Some(
        LoginOptions::new()
            .with_redirect_url(root)
            .with_redirect_callback(restore),
    )
}

/// Starts the login when there is no session. A failed login (e.g. the provider refused the
/// user, whose groups aren't allowed for this app) is shown with a button to try again instead
/// of starting the next login right away, which would redirect forever.
pub struct Login {
    auth: Option<OAuth2Context>,
    _auth_handle: Option<ContextHandle<OAuth2Context>>,
    /// Starting the login failed, e.g. storing its state
    start_error: Option<String>,
}

pub enum LoginMsg {
    Auth(OAuth2Context),
    Start,
}

impl Component for Login {
    type Message = LoginMsg;
    type Properties = ();

    fn create(ctx: &Context<Self>) -> Self {
        let (auth, auth_handle) = ctx
            .link()
            .context::<OAuth2Context>(ctx.link().callback(LoginMsg::Auth))
            .unzip();
        let login = Self {
            auth,
            _auth_handle: auth_handle,
            start_error: None,
        };
        login.start_if_needed(ctx);
        login
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            LoginMsg::Auth(auth) => {
                self.auth = Some(auth);
                self.start_if_needed(ctx);
            }
            LoginMsg::Start => {
                self.start_error = ctx
                    .link()
                    .context::<Agent<Client>>(Callback::noop())
                    .and_then(|(agent, _)| agent.start_login().err())
                    .map(|error| error.to_string());
            }
        }
        true
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        let failure = match (&self.start_error, &self.auth) {
            (Some(error), _) => error.clone(),
            (None, Some(OAuth2Context::Failed(error))) => error.clone(),
            (None, Some(OAuth2Context::NotAuthenticated { .. })) => {
                return html!(<Bullseye><Spinner/></Bullseye>);
            }
            _ => return Html::default(),
        };
        // The provider only reports a code, e.g. `login result: access_denied`
        let title = if failure.contains("access_denied") {
            "Kein Zugriff auf den Cable Editor".to_string()
        } else {
            format!("Anmeldung fehlgeschlagen: {failure}")
        };
        let hint = failure.contains("access_denied").then(|| {
            html! {
                <p>{"Das Konto ist beim Login-Anbieter nicht für diese Anwendung freigegeben. \
                    Bitte beim Support die Freigabe beantragen."}</p>
            }
        });
        html! {
            <Bullseye>
                <Alert inline=true title={title} r#type={AlertType::Danger}>
                    {hint}
                    <Button
                        variant={ButtonVariant::Secondary}
                        label="Erneut anmelden"
                        onclick={ctx.link().callback(|_| LoginMsg::Start)}
                    />
                </Alert>
            </Bullseye>
        }
    }
}

impl Login {
    /// Only without a session: after a failure the user decides when to try again.
    fn start_if_needed(&self, ctx: &Context<Self>) {
        if matches!(self.auth, Some(OAuth2Context::NotAuthenticated { .. })) {
            ctx.link().send_message(LoginMsg::Start);
        }
    }
}
