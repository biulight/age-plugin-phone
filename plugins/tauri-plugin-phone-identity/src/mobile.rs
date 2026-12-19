use serde::de::DeserializeOwned;
use tauri::{
    AppHandle, Runtime,
    plugin::{PluginApi, PluginHandle},
};

use crate::{
    AgreementReport, CapabilityReport, CleanupReport, Error, IdentityCustodyReport,
    IdentityStatusReport, LifecycleReport, PairingOfferScanReport, PairingStorageReport,
    PhonePairingReport, PhoneUnwrapReport, ProbeKeyReport, WifiAutoListenStatusReport,
};

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RevokePairingArgs {
    handle: String,
}

#[derive(serde::Serialize)]
struct SetWifiAutoListenArgs {
    enabled: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PairingArgs {
    #[serde(skip_serializing_if = "Option::is_none")]
    attempt_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    theme: Option<crate::PairingTheme>,
}

#[cfg(target_os = "android")]
const PLUGIN_IDENTIFIER: &str = "io.github.biulight.phone_identity";

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_phone_identity);

pub struct PhoneIdentity<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> Clone for PhoneIdentity<R> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> Result<PhoneIdentity<R>, Error> {
    #[cfg(target_os = "android")]
    let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, "PhoneIdentityPlugin")?;
    #[cfg(target_os = "ios")]
    let handle = api.register_ios_plugin(init_plugin_phone_identity)?;
    Ok(PhoneIdentity(handle))
}

impl<R: Runtime> PhoneIdentity<R> {
    pub(super) async fn presentation_language(
        &self,
        preference: Option<crate::LanguagePreference>,
    ) -> Result<crate::PresentationLanguage, Error> {
        #[derive(serde::Serialize)]
        struct Args {
            preference: Option<crate::LanguagePreference>,
        }
        self.0
            .run_mobile_plugin_async("presentationLanguage", Args { preference })
            .await
            .map_err(Into::into)
    }

    pub fn doctor_capabilities(&self) -> Result<CapabilityReport, Error> {
        self.0
            .run_mobile_plugin("doctorCapabilities", ())
            .map_err(Into::into)
    }

    pub fn doctor_identity_custody(&self) -> Result<IdentityCustodyReport, Error> {
        self.0
            .run_mobile_plugin("doctorIdentityCustody", ())
            .map_err(Into::into)
    }

    pub fn doctor_create_probe(&self) -> Result<ProbeKeyReport, Error> {
        self.0
            .run_mobile_plugin("doctorCreateProbe", ())
            .map_err(Into::into)
    }

    pub fn doctor_run_agreement(&self) -> Result<AgreementReport, Error> {
        self.0
            .run_mobile_plugin("doctorRunAgreement", ())
            .map_err(Into::into)
    }

    pub fn doctor_cleanup(&self) -> Result<CleanupReport, Error> {
        self.0
            .run_mobile_plugin("doctorCleanup", ())
            .map_err(Into::into)
    }

    pub fn doctor_pairing_storage(&self) -> Result<PairingStorageReport, Error> {
        self.0
            .run_mobile_plugin("doctorPairingStorage", ())
            .map_err(Into::into)
    }

    pub fn scan_pairing_offer(&self) -> Result<PairingOfferScanReport, Error> {
        self.0
            .run_mobile_plugin("scanPairingOffer", ())
            .map_err(Into::into)
    }

    pub(super) fn pair_phone(
        &self,
        theme: Option<crate::PairingTheme>,
    ) -> Result<PhonePairingReport, Error> {
        self.0
            .run_mobile_plugin(
                "pairPhone",
                PairingArgs {
                    attempt_id: None,
                    theme,
                },
            )
            .map_err(Into::into)
    }

    pub(super) async fn pair_phone_usb(
        &self,
        attempt_id: Option<String>,
        theme: Option<crate::PairingTheme>,
    ) -> Result<PhonePairingReport, Error> {
        self.0
            .run_mobile_plugin_async("pairPhoneUsb", PairingArgs { attempt_id, theme })
            .await
            .map_err(Into::into)
    }

    pub(super) async fn pair_phone_wifi(
        &self,
        attempt_id: Option<String>,
        theme: Option<crate::PairingTheme>,
    ) -> Result<PhonePairingReport, Error> {
        self.0
            .run_mobile_plugin_async("pairPhoneWifi", PairingArgs { attempt_id, theme })
            .await
            .map_err(Into::into)
    }

    pub async fn cancel_pairing(&self, attempt_id: String) -> Result<bool, Error> {
        #[derive(serde::Deserialize)]
        struct Report {
            cancelled: bool,
        }
        let report: Report = self
            .0
            .run_mobile_plugin_async(
                "cancelPairing",
                PairingArgs {
                    attempt_id: Some(attempt_id),
                    theme: None,
                },
            )
            .await?;
        Ok(report.cancelled)
    }

    pub fn unwrap_phone(&self) -> Result<PhoneUnwrapReport, Error> {
        self.0
            .run_mobile_plugin("unwrapPhone", ())
            .map_err(Into::into)
    }

    pub fn set_wifi_auto_listen(&self, enabled: bool) -> Result<WifiAutoListenStatusReport, Error> {
        self.0
            .run_mobile_plugin("setWifiAutoListen", SetWifiAutoListenArgs { enabled })
            .map_err(Into::into)
    }

    pub fn wifi_auto_listen_status(&self) -> Result<WifiAutoListenStatusReport, Error> {
        self.0
            .run_mobile_plugin("wifiAutoListenStatus", ())
            .map_err(Into::into)
    }

    pub fn runtime_status(&self) -> Result<crate::PhoneRuntimeStatus, Error> {
        self.0
            .run_mobile_plugin("runtimeStatus", ())
            .map_err(Into::into)
    }

    pub fn identity_status(&self) -> Result<IdentityStatusReport, Error> {
        self.0
            .run_mobile_plugin("identityStatus", ())
            .map_err(Into::into)
    }

    pub fn provision_identity(&self) -> Result<IdentityStatusReport, Error> {
        self.0
            .run_mobile_plugin("provisionIdentity", ())
            .map_err(Into::into)
    }

    pub fn revoke_pairing(&self, handle: String) -> Result<LifecycleReport, Error> {
        self.0
            .run_mobile_plugin("revokePairing", RevokePairingArgs { handle })
            .map_err(Into::into)
    }

    pub fn delete_identity(&self) -> Result<LifecycleReport, Error> {
        self.0
            .run_mobile_plugin("deleteIdentity", ())
            .map_err(Into::into)
    }
}
