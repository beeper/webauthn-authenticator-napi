use napi::threadsafe_function::ThreadsafeFunction;
#[cfg(feature = "cable")]
use napi::threadsafe_function::ThreadsafeFunctionCallMode;
use napi::{Error, Result, Status};
use napi_derive::napi;
#[cfg(any(feature = "cable", all(windows, feature = "win10")))]
use serde::{de::DeserializeOwned, Serialize};
#[cfg(feature = "cable")]
use serde_json::Map;
use serde_json::Value;
#[cfg(feature = "cable")]
use std::fmt;
#[cfg(any(feature = "cable", all(windows, feature = "win10")))]
use url::Url;
#[cfg(feature = "cable")]
use webauthn_authenticator_rs::types::{CableRequestType, CableState, EnrollSampleStatus};
#[cfg(feature = "cable")]
use webauthn_authenticator_rs::ui::UiCallback;
#[cfg(any(feature = "cable", all(windows, feature = "win10")))]
use webauthn_rs_proto::{CreationChallengeResponse, RequestChallengeResponse};
#[cfg(feature = "cable")]
use webauthn_rs_proto::{RegisterPublicKeyCredential, ResidentKeyRequirement};

type UiThreadsafeFunction = ThreadsafeFunction<Value, (), Value, Status, false>;

#[cfg(debug_assertions)]
const DEFAULT_DEBUG_LOG_FILTER: &str = concat!(
    "warn,",
    "webauthn_authenticator_rs::cable=trace,",
    "webauthn_authenticator_rs::ctap2=trace,",
    "webauthn_authenticator_rs=debug,",
    "tokio_tungstenite=debug,",
    "tungstenite=debug,",
    "btleplug=debug,",
    "bluez_async=debug"
);

#[cfg(feature = "cable")]
enum CableUiEvent {
    RequestPin,
    RequestTouch,
    Processing,
    FingerprintEnrollmentFeedback {
        remaining_samples: u32,
        feedback: Option<EnrollSampleStatus>,
    },
    CableQrCode {
        request_type: CableRequestType,
        url: String,
    },
    DismissQrCode,
    CableStatusUpdate {
        state: CableState,
    },
}

#[cfg(feature = "cable")]
impl From<CableUiEvent> for Value {
    fn from(event: CableUiEvent) -> Self {
        let mut payload = Map::new();

        match event {
            CableUiEvent::RequestPin => {
                payload.insert("event".to_owned(), Value::String("requestPin".to_owned()));
            }
            CableUiEvent::RequestTouch => {
                payload.insert("event".to_owned(), Value::String("requestTouch".to_owned()));
            }
            CableUiEvent::Processing => {
                payload.insert("event".to_owned(), Value::String("processing".to_owned()));
            }
            CableUiEvent::FingerprintEnrollmentFeedback {
                remaining_samples,
                feedback,
            } => {
                payload.insert(
                    "event".to_owned(),
                    Value::String("fingerprintEnrollmentFeedback".to_owned()),
                );
                payload.insert(
                    "remainingSamples".to_owned(),
                    Value::from(remaining_samples),
                );

                if let Some(feedback) = feedback {
                    payload.insert(
                        "fingerprintFeedback".to_owned(),
                        Value::String(fingerprint_feedback_label(feedback).to_owned()),
                    );
                }
            }
            CableUiEvent::CableQrCode { request_type, url } => {
                payload.insert("event".to_owned(), Value::String("cableQrCode".to_owned()));
                payload.insert(
                    "requestType".to_owned(),
                    Value::String(cable_request_type_label(request_type).to_owned()),
                );
                payload.insert("url".to_owned(), Value::String(url));
            }
            CableUiEvent::DismissQrCode => {
                payload.insert(
                    "event".to_owned(),
                    Value::String("dismissQrCode".to_owned()),
                );
            }
            CableUiEvent::CableStatusUpdate { state } => {
                payload.insert(
                    "event".to_owned(),
                    Value::String("cableStatusUpdate".to_owned()),
                );
                payload.insert(
                    "state".to_owned(),
                    Value::String(cable_state_label(state).to_owned()),
                );
            }
        };

        Value::Object(payload)
    }
}

#[cfg(feature = "cable")]
struct NodeUiCallback {
    on_event: UiThreadsafeFunction,
}

#[cfg(feature = "cable")]
impl NodeUiCallback {
    fn new(on_event: UiThreadsafeFunction) -> Self {
        Self { on_event }
    }

    fn emit(&self, event: CableUiEvent) {
        let _ = self
            .on_event
            .call(event.into(), ThreadsafeFunctionCallMode::NonBlocking);
    }
}

#[cfg(feature = "cable")]
impl fmt::Debug for NodeUiCallback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NodeUiCallback").finish_non_exhaustive()
    }
}

#[cfg(feature = "cable")]
impl UiCallback for NodeUiCallback {
    fn request_pin(&self) -> Option<String> {
        self.emit(CableUiEvent::RequestPin);
        None
    }

    fn request_touch(&self) {
        self.emit(CableUiEvent::RequestTouch);
    }

    fn processing(&self) {
        self.emit(CableUiEvent::Processing);
    }

    fn fingerprint_enrollment_feedback(
        &self,
        remaining_samples: u32,
        feedback: Option<EnrollSampleStatus>,
    ) {
        self.emit(CableUiEvent::FingerprintEnrollmentFeedback {
            remaining_samples,
            feedback,
        });
    }

    fn cable_qr_code(&self, request_type: CableRequestType, url: String) {
        self.emit(CableUiEvent::CableQrCode { request_type, url });
    }

    fn dismiss_qr_code(&self) {
        self.emit(CableUiEvent::DismissQrCode);
    }

    fn cable_status_update(&self, state: CableState) {
        self.emit(CableUiEvent::CableStatusUpdate { state });
    }
}

#[napi]
pub fn supported_backends() -> Vec<String> {
    init_debug_logging();

    let mut backends = Vec::new();

    if cfg!(feature = "cable") {
        backends.push("cable".to_owned());
    }

    if cfg!(all(windows, feature = "win10")) {
        backends.push("win10".to_owned());
    }

    backends
}

#[napi]
pub fn win10_api_version() -> Option<u32> {
    init_debug_logging();

    #[cfg(all(windows, feature = "win10"))]
    {
        return Some(webauthn_authenticator_rs::win10::Win10::api_version());
    }

    #[cfg(not(all(windows, feature = "win10")))]
    {
        None
    }
}

#[napi]
pub fn win10_supports_cable() -> bool {
    init_debug_logging();

    #[cfg(all(windows, feature = "win10"))]
    {
        return webauthn_authenticator_rs::win10::Win10::supports_cable();
    }

    #[cfg(not(all(windows, feature = "win10")))]
    {
        false
    }
}

#[napi(
    ts_args_type = "origin: string, options: CreationChallengeResponse",
    ts_return_type = "Promise<RegisterPublicKeyCredential>"
)]
pub async fn win10_register(origin: String, options: Value) -> Result<Value> {
    init_debug_logging();

    #[cfg(all(windows, feature = "win10"))]
    {
        use webauthn_authenticator_rs::WebauthnAuthenticator;

        let origin = parse_origin(&origin)?;
        let options: CreationChallengeResponse = parse_json(options, "creation options")?;

        let credential = tokio::task::spawn_blocking(move || {
            let mut authenticator = webauthn_authenticator_rs::win10::Win10::default();
            authenticator.do_registration(origin, options)
        })
        .await
        .map_err(join_error)?
        .map_err(authenticator_error)?;

        return to_json(credential);
    }

    #[cfg(not(all(windows, feature = "win10")))]
    {
        let _ = (origin, options);
        Err(not_supported(
            "win10 backend is only available in Windows builds",
        ))
    }
}

#[napi(
    ts_args_type = "origin: string, options: RequestChallengeResponse",
    ts_return_type = "Promise<PublicKeyCredential>"
)]
pub async fn win10_authenticate(origin: String, options: Value) -> Result<Value> {
    init_debug_logging();

    #[cfg(all(windows, feature = "win10"))]
    {
        use webauthn_authenticator_rs::WebauthnAuthenticator;

        let origin = parse_origin(&origin)?;
        let options = parse_request_options(&origin, options)?;

        let credential = tokio::task::spawn_blocking(move || {
            let mut authenticator = webauthn_authenticator_rs::win10::Win10::default();
            authenticator.do_authentication(origin, options)
        })
        .await
        .map_err(join_error)?
        .map_err(authenticator_error)?;

        return to_json(credential);
    }

    #[cfg(not(all(windows, feature = "win10")))]
    {
        let _ = (origin, options);
        Err(not_supported(
            "win10 backend is only available in Windows builds",
        ))
    }
}

#[napi(
    ts_args_type = "origin: string, options: CreationChallengeResponse, onEvent: (event: CableUiEvent) => void",
    ts_return_type = "Promise<RegisterPublicKeyCredential>"
)]
pub async fn cable_register(
    origin: String,
    options: Value,
    on_event: UiThreadsafeFunction,
) -> Result<Value> {
    init_debug_logging();

    #[cfg(feature = "cable")]
    {
        use webauthn_authenticator_rs::cable::connect_cable_authenticator;
        use webauthn_authenticator_rs::WebauthnAuthenticator;

        let origin = parse_origin(&origin)?;
        let options: CreationChallengeResponse = parse_json(options, "creation options")?;
        let request_type = registration_request_type(&options);
        let ui = NodeUiCallback::new(on_event);
        let mut authenticator = connect_cable_authenticator(request_type, &ui)
            .await
            .map_err(authenticator_error)?;
        let credential: RegisterPublicKeyCredential =
            tokio::task::block_in_place(|| authenticator.do_registration(origin, options))
                .map_err(authenticator_error)?;

        return to_json(credential);
    }

    #[cfg(not(feature = "cable"))]
    {
        let _ = (origin, options, on_event);
        Err(not_supported(
            "cable backend was not compiled into this build",
        ))
    }
}

#[napi(
    ts_args_type = "origin: string, options: RequestChallengeResponse, onEvent: (event: CableUiEvent) => void",
    ts_return_type = "Promise<PublicKeyCredential>"
)]
pub async fn cable_authenticate(
    origin: String,
    options: Value,
    on_event: UiThreadsafeFunction,
) -> Result<Value> {
    init_debug_logging();

    #[cfg(feature = "cable")]
    {
        use webauthn_authenticator_rs::cable::connect_cable_authenticator;
        use webauthn_authenticator_rs::WebauthnAuthenticator;

        let origin = parse_origin(&origin)?;
        let options = parse_request_options(&origin, options)?;
        let ui = NodeUiCallback::new(on_event);
        let mut authenticator = connect_cable_authenticator(CableRequestType::GetAssertion, &ui)
            .await
            .map_err(authenticator_error)?;
        let credential =
            tokio::task::block_in_place(|| authenticator.do_authentication(origin, options))
                .map_err(authenticator_error)?;

        return to_json(credential);
    }

    #[cfg(not(feature = "cable"))]
    {
        let _ = (origin, options, on_event);
        Err(not_supported(
            "cable backend was not compiled into this build",
        ))
    }
}

#[napi]
pub fn cable_get_tunnel_domain(domain_id: u32) -> Option<String> {
    init_debug_logging();

    #[cfg(feature = "cable")]
    {
        let domain_id = u16::try_from(domain_id).ok()?;
        return webauthn_authenticator_rs::cable::get_domain(domain_id);
    }

    #[cfg(not(feature = "cable"))]
    {
        let _ = domain_id;
        None
    }
}

#[cfg(any(feature = "cable", all(windows, feature = "win10")))]
fn parse_origin(origin: &str) -> Result<Url> {
    Url::parse(origin).map_err(|err| invalid_arg(format!("invalid origin URL: {err}")))
}

#[cfg(any(feature = "cable", all(windows, feature = "win10")))]
fn parse_json<T>(value: Value, label: &str) -> Result<T>
where
    T: DeserializeOwned,
{
    serde_json::from_value(value).map_err(|err| invalid_arg(format!("invalid {label}: {err}")))
}

#[cfg(any(feature = "cable", all(windows, feature = "win10")))]
fn parse_request_options(origin: &Url, mut value: Value) -> Result<RequestChallengeResponse> {
    if let Some(public_key) = value.get_mut("publicKey").and_then(Value::as_object_mut) {
        let needs_default_rp_id =
            !public_key.contains_key("rpId") || public_key.get("rpId") == Some(&Value::Null);

        if needs_default_rp_id {
            let rp_id = origin.domain().ok_or_else(|| {
                invalid_arg("request options publicKey.rpId is required when origin has no domain")
            })?;
            public_key.insert("rpId".to_owned(), Value::String(rp_id.to_owned()));
        }

        if !public_key.contains_key("allowCredentials")
            || public_key.get("allowCredentials") == Some(&Value::Null)
        {
            public_key.insert("allowCredentials".to_owned(), Value::Array(Vec::new()));
        }

        if !public_key.contains_key("userVerification")
            || public_key.get("userVerification") == Some(&Value::Null)
        {
            public_key.insert(
                "userVerification".to_owned(),
                Value::String("preferred".to_owned()),
            );
        }

        if let Some(hints) = public_key.get_mut("hints").and_then(Value::as_array_mut) {
            hints.retain(|hint| {
                matches!(
                    hint.as_str(),
                    Some("security-key" | "client-device" | "hybrid")
                )
            });
        }
    }

    parse_json(value, "request options")
}

#[cfg(any(feature = "cable", all(windows, feature = "win10")))]
fn to_json<T>(value: T) -> Result<Value>
where
    T: Serialize,
{
    serde_json::to_value(value).map_err(|err| {
        Error::new(
            Status::GenericFailure,
            format!("JSON serialization failed: {err}"),
        )
    })
}

#[cfg(any(feature = "cable", all(windows, feature = "win10")))]
fn invalid_arg(message: impl Into<String>) -> Error {
    Error::new(Status::InvalidArg, message.into())
}

#[allow(dead_code)]
fn not_supported(message: impl Into<String>) -> Error {
    Error::new(Status::GenericFailure, message.into())
}

#[cfg(debug_assertions)]
fn init_debug_logging() {
    static INIT: std::sync::Once = std::sync::Once::new();

    INIT.call_once(|| {
        let filter = std::env::var("RUST_LOG")
            .ok()
            .and_then(|value| tracing_subscriber::EnvFilter::try_new(value).ok())
            .unwrap_or_else(|| tracing_subscriber::EnvFilter::new(DEFAULT_DEBUG_LOG_FILTER));

        let _ = tracing_log::LogTracer::init();
        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_writer(std::io::stderr)
            .try_init();
    });
}

#[cfg(not(debug_assertions))]
fn init_debug_logging() {}

#[cfg(any(feature = "cable", all(windows, feature = "win10")))]
fn authenticator_error(err: webauthn_authenticator_rs::prelude::WebauthnCError) -> Error {
    Error::new(
        Status::GenericFailure,
        format!("webauthn-authenticator-rs error: {err} ({err:?})"),
    )
}

#[cfg(all(windows, feature = "win10"))]
fn join_error(err: tokio::task::JoinError) -> Error {
    Error::new(
        Status::GenericFailure,
        format!("blocking task failed: {err}"),
    )
}

#[cfg(feature = "cable")]
fn registration_request_type(options: &CreationChallengeResponse) -> CableRequestType {
    let Some(selection) = options.public_key.authenticator_selection.as_ref() else {
        return CableRequestType::MakeCredential;
    };

    if selection.require_resident_key
        || matches!(
            selection.resident_key,
            Some(ResidentKeyRequirement::Preferred | ResidentKeyRequirement::Required)
        )
    {
        CableRequestType::DiscoverableMakeCredential
    } else {
        CableRequestType::MakeCredential
    }
}

#[cfg(feature = "cable")]
fn cable_request_type_label(request_type: CableRequestType) -> &'static str {
    match request_type {
        CableRequestType::GetAssertion => "getAssertion",
        CableRequestType::MakeCredential => "makeCredential",
        CableRequestType::DiscoverableMakeCredential => "discoverableMakeCredential",
    }
}

#[cfg(feature = "cable")]
fn cable_state_label(state: CableState) -> &'static str {
    match state {
        CableState::ConnectingToTunnelServer => "connectingToTunnelServer",
        CableState::WaitingForInitiatorConnection => "waitingForInitiatorConnection",
        CableState::Handshaking => "handshaking",
        CableState::WaitingForInitiatorResponse => "waitingForInitiatorResponse",
        CableState::WaitingForInitiatorCommand => "waitingForInitiatorCommand",
        CableState::Processing => "processing",
        CableState::WaitingForAuthenticatorResponse => "waitingForAuthenticatorResponse",
    }
}

#[cfg(feature = "cable")]
fn fingerprint_feedback_label(feedback: EnrollSampleStatus) -> &'static str {
    match feedback {
        EnrollSampleStatus::Good => "good",
        EnrollSampleStatus::TooHigh => "tooHigh",
        EnrollSampleStatus::TooLow => "tooLow",
        EnrollSampleStatus::TooLeft => "tooLeft",
        EnrollSampleStatus::TooRight => "tooRight",
        EnrollSampleStatus::TooFast => "tooFast",
        EnrollSampleStatus::TooSlow => "tooSlow",
        EnrollSampleStatus::PoorQuality => "poorQuality",
        EnrollSampleStatus::TooSkewed => "tooSkewed",
        EnrollSampleStatus::TooShort => "tooShort",
        EnrollSampleStatus::MergeFailure => "mergeFailure",
        EnrollSampleStatus::AlreadyExists => "alreadyExists",
        EnrollSampleStatus::NoUserActivity => "noUserActivity",
        EnrollSampleStatus::NoUserPresenceTransition => "noUserPresenceTransition",
    }
}
