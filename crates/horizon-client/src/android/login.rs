//! Native account panel; authentication is shared with the desktop launcher.
use super::pages::{Action, button};
use crate::account::{self, Account, Accounts, Secrets, SignIn, SignInState};
use horizon_client::ui_theme::{Face, Icon, Ui, color};

fn login_message_ar(message: &str) -> String {
    match message {
        "Sign-in cancelled." => "تم إلغاء تسجيل الدخول.".into(),
        "The sign-in code expired. Start again." => {
            "انتهت صلاحية رمز تسجيل الدخول. ابدأ من جديد.".into()
        }
        "Sign-in was declined in the browser." => "تم رفض تسجيل الدخول في المتصفح.".into(),
        "The sign-in code was not recognised. Start again." => {
            "لم يتم التعرّف على رمز تسجيل الدخول. ابدأ من جديد.".into()
        }
        "Microsoft returned an unreadable sign-in response. Try again." => {
            "تعذّرت قراءة استجابة تسجيل الدخول من Microsoft. حاول مجددًا.".into()
        }
        "Microsoft sign-in failed." => "فشل تسجيل الدخول إلى Microsoft.".into(),
        "Microsoft sign-in is coming soon. Until then the game plays offline: single player, LAN and servers in offline mode." => {
            "تسجيل الدخول إلى Microsoft سيتوفر قريبًا. يمكنك حاليًا اللعب دون اتصال، أو في نمطي اللعب الفردي وLAN، وعلى الخوادم التي تدعم اللعب دون اتصال.".into()
        }
        "Microsoft refused this launcher's app registration (client ID)." => {
            "رفضت Microsoft تسجيل التطبيق. تحقق من معرّف العميل.".into()
        }
        "Xbox Live refused the sign-in." => "رفضت Xbox Live تسجيل الدخول.".into(),
        "This Microsoft account has no Xbox profile yet. Sign in once at xbox.com to create one, then try again." => {
            "لا يملك حساب Microsoft هذا ملف Xbox بعد. سجّل الدخول مرة واحدة إلى xbox.com لإنشائه ثم حاول مجددًا.".into()
        }
        "Xbox Live is not available in your country or region." => {
            "Xbox Live غير متاح في بلدك أو منطقتك.".into()
        }
        "This account needs adult verification on xbox.com before it can play." => {
            "يحتاج هذا الحساب إلى تحقق أحد الوالدين على xbox.com قبل اللعب.".into()
        }
        "This is a child account: an adult has to add it to a Microsoft family first." => {
            "هذا حساب طفل؛ يجب على شخص بالغ إضافته إلى عائلة Microsoft أولًا.".into()
        }
        "The Minecraft services refused the sign-in." => {
            "رفضت خدمات Minecraft تسجيل الدخول.".into()
        }
        "The Minecraft services refused this launcher: its app is not approved by Mojang yet." => {
            "رفضت خدمات Minecraft هذا اللانشر؛ لم توافق Mojang على التطبيق بعد.".into()
        }
        "Too many sign-ins in a short time. Wait a minute and try again." => {
            "محاولات تسجيل الدخول كثيرة. انتظر دقيقة ثم حاول مجددًا.".into()
        }
        "Could not check which games this account owns." => {
            "تعذّر التحقق من الألعاب التي يملكها هذا الحساب.".into()
        }
        "Could not read the Minecraft profile." => "تعذّرت قراءة ملف Minecraft الشخصي.".into(),
        "This account doesn't own Minecraft: Java Edition." => {
            "هذا الحساب لا يملك Minecraft: Java Edition.".into()
        }
        "Your Microsoft sign-in expired. Sign in again." => {
            "انتهت صلاحية تسجيل الدخول إلى Microsoft. سجّل الدخول مجددًا.".into()
        }
        "This account has no Minecraft profile yet. Create one at minecraft.net, then sign in again." => {
            "لا يملك هذا الحساب ملف Minecraft شخصيًا بعد. أنشئ ملفًا على minecraft.net ثم سجّل الدخول مجددًا.".into()
        }
        "This account has another Minecraft profile. Sign in again." => {
            "لدى هذا الحساب ملف Minecraft شخصي آخر. سجّل الدخول مجددًا.".into()
        }
        "That account isn't signed in." => "هذا الحساب غير مسجّل الدخول.".into(),
        "That account was signed out while sign-in was in progress. Add it again to continue." => {
            "تم تسجيل الخروج من هذا الحساب أثناء تسجيل الدخول. أضفه مجددًا للمتابعة.".into()
        }
        "Enter your Ely.by username and password." => {
            "أدخل اسم المستخدم وكلمة المرور لحساب Ely.by.".into()
        }
        "Enter your Ely.by two-factor code and try again." => {
            "أدخل رمز التحقق الثنائي لحساب Ely.by ثم حاول مجددًا.".into()
        }
        "The two-factor code must contain six digits." => {
            "يجب أن يتكون رمز التحقق الثنائي من ستة أرقام.".into()
        }
        "Ely.by sign-in was refused. Check your credentials or sign in again." => {
            "رفض Ely.by تسجيل الدخول. تحقق من بياناتك أو سجّل الدخول مجددًا.".into()
        }
        "Your Ely.by two-factor code was rejected or expired. Enter a fresh six-digit code and try again." => {
            "رُفض رمز التحقق الثنائي من Ely.by أو انتهت صلاحيته. أدخل رمزًا جديدًا من ستة أرقام.".into()
        }
        "Ely.by is receiving too many requests. Try again later." => {
            "يتلقى Ely.by طلبات كثيرة. حاول مجددًا لاحقًا.".into()
        }
        "Ely.by is temporarily unavailable. Try again later."
        | "Ely.by is unavailable. Try again later." => {
            "خدمة Ely.by غير متاحة مؤقتًا. حاول مجددًا لاحقًا.".into()
        }
        "Ely.by returned an invalid Minecraft profile." => {
            "أعاد Ely.by ملف Minecraft شخصيًا غير صالح.".into()
        }
        "Ely.by returned another profile. Sign in again." => {
            "أعاد Ely.by ملفًا شخصيًا آخر. سجّل الدخول مجددًا.".into()
        }
        "Code copied. Paste it on the Microsoft page." => {
            "نُسخ الرمز. ألصقه في صفحة Microsoft.".into()
        }
        "Could not copy the code. Try again." => "تعذّر نسخ الرمز. حاول مجددًا.".into(),
        "Unexpected Microsoft sign-in URL." => {
            "رابط تسجيل الدخول إلى Microsoft غير متوقع.".into()
        }
        "Android activity unavailable" => "نشاط Android غير متاح.".into(),
        "This server is in online mode. Sign in with a Microsoft account in the Horizon launcher to join it." => {
            "يعمل هذا الخادم بنمط اللعب عبر الإنترنت. سجّل الدخول بحساب Microsoft من لانشر Horizon للانضمام إليه.".into()
        }
        _ if message.starts_with("Could not reach ") => {
            let rest = message.trim_start_matches("Could not reach ");
            let service = rest.split(" (").next().unwrap_or(rest);
            let service_ar = match service {
                "Microsoft" => "Microsoft",
                "Xbox Live" => "Xbox Live",
                "the Minecraft services" => "خدمات Minecraft",
                "Ely.by" => "Ely.by",
                _ => "الخدمة",
            };
            format!("تعذّر الاتصال بـ {service_ar}. تحقق من اتصال الإنترنت.")
        }
        _ if message.starts_with("Microsoft is temporarily unavailable (HTTP ") => {
            let code = message
                .trim_start_matches("Microsoft is temporarily unavailable (HTTP ")
                .split(')')
                .next()
                .unwrap_or("");
            format!("خدمة Microsoft غير متاحة مؤقتًا (HTTP {code}). حاول مجددًا لاحقًا.")
        }
        _ if message.starts_with("Signed in as ") => {
            format!("تم تسجيل الدخول باسم {}", message.trim_start_matches("Signed in as "))
        }
        _ if message.starts_with("Ely.by sign-in was refused") => {
            "رفض Ely.by تسجيل الدخول. تحقق من بياناتك وحاول مجددًا.".into()
        }
        _ if message.starts_with("Xbox Live refused the sign-in (error ") => {
            let code = message
                .trim_start_matches("Xbox Live refused the sign-in (error ")
                .trim_end_matches(").");
            format!("رفضت Xbox Live تسجيل الدخول (رمز الخطأ {code}).")
        }
        _ if message.starts_with("Could not ") || message.starts_with("Invalid ") => {
            "تعذّر إكمال العملية بسبب بيانات غير صالحة. تحقق من المعلومات وحاول مجددًا.".into()
        }
        _ => "تعذّر إكمال تسجيل الدخول. تحقق من بياناتك واتصالك ثم حاول مجددًا.".into(),
    }
}

fn login_surface() -> u32 {
    horizon_client::ui_theme::active_theme().surface
}
fn login_surface_high() -> u32 {
    horizon_client::ui_theme::active_theme().surface_bright
}
fn login_border() -> u32 {
    horizon_client::ui_theme::active_theme().border
}
fn login_text() -> u32 {
    horizon_client::ui_theme::active_theme().text_primary
}
fn login_muted() -> u32 {
    horizon_client::ui_theme::active_theme().text_muted
}
fn login_accent() -> u32 {
    horizon_client::ui_theme::active_theme().accent
}
fn login_border_strong() -> u32 {
    horizon_client::ui_theme::active_theme().border_strong
}
fn login_surface_selected() -> u32 {
    horizon_client::ui_theme::active_theme().surface_selected
}
fn login_danger() -> u32 {
    horizon_client::ui_theme::active_theme().danger
}
fn login_diamond() -> u32 {
    color::hex(0x38BDF8, 255)
}

pub(super) struct Login {
    pub choosing: bool,
    pub providers: bool,
    pub offline: bool,
    pub saved_accounts: Vec<Account>,
    pub account_offset: usize,
    pub ely: bool,
    pub username: String,
    pub password: String,
    pub otp: String,
    pub visible: bool,
    pub signed_in: bool,
    pub profile: Option<String>,
    task: Option<SignIn>,
    auto_open_device: bool,
    state: Option<SignInState>,
    message: String,
}
impl Login {
    pub fn new() -> Self {
        let mut login = Self {
            choosing: false,
            providers: false,
            offline: false,
            saved_accounts: vec![],
            account_offset: 0,
            ely: false,
            username: String::new(),
            password: String::new(),
            otp: String::new(),
            visible: false,
            signed_in: false,
            profile: None,
            task: None,
            auto_open_device: false,
            state: None,
            message: String::new(),
        };
        login.refresh_status();
        login
    }
    pub(super) fn refresh_status(&mut self) {
        let accounts = Accounts::load();
        let account = accounts.selected().cloned();
        self.saved_accounts = accounts.accounts;
        self.profile = account.as_ref().map(|a| a.name.clone());
        self.signed_in = account.is_some_and(|a| {
            account::store()
                .get(&a.key())
                .ok()
                .flatten()
                .is_some_and(|s| serde_json::from_str::<Secrets>(&s).is_ok())
        });
    }
    fn provider_name(&self) -> &'static str {
        self.profile
            .as_deref()
            .and_then(|name| self.saved_accounts.iter().find(|a| a.name == name))
            .map(|a| match a.provider {
                account::Provider::Ely => "Ely.by",
                account::Provider::Microsoft => "Microsoft",
            })
            .unwrap_or("Microsoft")
    }

    pub fn status(&self, offline_name: &str) -> String {
        match (&self.profile, self.signed_in) {
            (Some(name), true) => {
                format!("مسجّل الدخول باسم {name} · {}", self.provider_name())
            }
            (Some(name), false) => format!("يلزم تسجيل الدخول باسم {name}"),
            _ if self.pending() => "جارٍ تسجيل الدخول...".into(),
            _ if !offline_name.trim().is_empty() => format!("دون اتصال: {offline_name}"),
            _ => "دون اتصال / تسجيل الدخول".into(),
        }
    }

    pub fn pending(&self) -> bool {
        self.task.is_some()
    }
    pub fn hide(&mut self) {
        self.password.clear();
        self.otp.clear();
        self.visible = false;
    }
    pub fn close(&mut self) {
        self.password.clear();
        self.otp.clear();
        self.auto_open_device = false;
        if let Some(task) = self.task.take() {
            task.cancel();
        }
        self.state = None;
        self.visible = false;
    }
    pub fn start(&mut self, id: &str) {
        self.start_device(id);
        self.auto_open_device = true;
    }
    pub fn start_device(&mut self, id: &str) {
        self.close();
        self.ely = false;
        self.choosing = false;
        self.visible = true;
        let id = id.trim();
        if !account::legacy_client(id)
            && (id.len() != 36
                || !id.chars().enumerate().all(|(i, c)| {
                    if [8, 13, 18, 23].contains(&i) {
                        c == '-'
                    } else {
                        c.is_ascii_hexdigit()
                    }
                }))
        {
            self.message = "سجّل تطبيق Microsoft العام أولًا، ثم أدخل معرّف العميل.".into();
            return;
        }
        self.message.clear();
        self.task = Some(SignIn::start_with_client_id(Some(id.into())));
        self.state = Some(SignInState::Starting);
    }
    /// Reports completion so views can switch their provider-scoped selection,
    /// including when the account panel was closed during browser sign-in.
    pub fn poll(&mut self) -> bool {
        let mut completed = false;
        if let Some(task) = &self.task {
            self.state = Some(task.state());
            if let Some(SignInState::Done(result)) = &self.state {
                self.message = match result {
                    Ok(a) => format!("تم تسجيل الدخول باسم {}", a.name),
                    Err(e) => login_message_ar(e),
                };
                self.task = None;
                self.refresh_status();
                completed = true;
            }
        }
        if self.auto_open_device && matches!(self.state, Some(SignInState::Code(_))) {
            self.auto_open_device = false;
            self.open_link();
        }
        completed
    }
    pub fn start_ely(&mut self) {
        if let Some(task) = self.task.take() {
            task.cancel();
        }
        self.message.clear();
        self.task = Some(SignIn::start_ely(
            self.username.clone(),
            std::mem::take(&mut self.password),
            std::mem::take(&mut self.otp),
        ));
        self.state = Some(SignInState::Starting);
    }
    pub fn field(&self, name: &str) -> Option<&str> {
        match name {
            "ely_username" => Some(&self.username),
            "ely_password" => Some(&self.password),
            "ely_otp" => Some(&self.otp),
            _ => None,
        }
    }
    pub fn edit(&mut self, field: Option<&str>, output: &horizon_client::osk::Output) -> bool {
        let value = match field {
            Some("ely_username") => &mut self.username,
            Some("ely_password") => &mut self.password,
            Some("ely_otp") => &mut self.otp,
            _ => return false,
        };
        match output {
            horizon_client::osk::Output::Text(text) if value.len() + text.len() <= 1024 => {
                value.push_str(text);
            }
            horizon_client::osk::Output::Backspace => {
                value.pop();
            }
            _ => {}
        }
        true
    }
    pub fn sign_out(&mut self) {
        self.close();
        self.visible = true;
        let mut accounts = Accounts::load();
        if let Some(a) = accounts.selected().cloned() {
            self.message = match accounts
                .remove_when_idle(account::store(), &a.key())
                .and_then(|_| accounts.save())
            {
                Ok(()) => "تم تسجيل الخروج. يمكنك اللعب دون اتصال.".into(),
                Err(e) => login_message_ar(&e),
            };
        }
        self.refresh_status();
    }
    pub fn copy_code(&mut self) {
        if let Some(SignInState::Code(code)) = &self.state {
            self.message = if crate::platform::copy_login_code(&code.user_code) {
                login_message_ar("Code copied. Paste it on the Microsoft page.")
            } else {
                login_message_ar("Could not copy the code. Try again.")
            };
        }
    }
    pub fn open_link(&mut self) {
        if let Some(SignInState::Code(code)) = &self.state {
            let mut url = url::Url::parse(&code.verification_uri).ok();
            if let Some(uri) = &mut url {
                uri.query_pairs_mut().append_pair("otc", &code.user_code);
            }
            let url = url
                .map(String::from)
                .unwrap_or_else(|| code.verification_uri.clone());
            self.copy_code();
            if let Err(e) = crate::platform::open_login_url(&url) {
                self.message = login_message_ar(&e);
            }
        }
    }
    pub fn review_app(&mut self) {
        if let Err(e) = crate::platform::open_login_url("https://aka.ms/mce-reviewappid") {
            self.message = login_message_ar(&e);
        }
    }
    pub fn session(id: &str) -> Result<Option<(Account, Secrets)>, String> {
        account::session::selected_session(id.trim())
    }
    #[allow(clippy::too_many_arguments)]
    fn account_row(
        &self,
        ui: &mut Ui,
        targets: &mut Vec<([f32; 4], Action)>,
        rect: [f32; 4],
        name: &str,
        detail: &str,
        current: bool,
        action: Action,
    ) {
        let [x, y, w, h] = rect;
        let fill = if current {
            login_surface_selected()
        } else {
            login_surface()
        };
        let border_col = if current {
            login_accent()
        } else {
            login_border()
        };
        ui.rounded(x, y, w, h, 8.0, fill);
        ui.stroke_rounded(x, y, w, h, 8.0, 2.0, border_col);
        let avatar = (h - 12.0).clamp(32.0, 40.0);
        ui.avatar_head_2d(x + 10.0, y + (h - avatar) * 0.5, avatar, name);
        let tx = x + avatar + 22.0;
        let fitted = ui.fit_text(Face::SemiBold, 14.0, name, (w - avatar - 60.0).max(60.0));
        ui.text(Face::SemiBold, 14.0, tx, y + 7.0, login_text(), &fitted);
        let detail = if current {
            format!("{detail} · نشط")
        } else {
            detail.to_owned()
        };
        let fitted_detail = ui.fit_text(Face::Regular, 12.0, &detail, (w - avatar - 60.0).max(60.0));
        ui.text(
            Face::Regular,
            12.0,
            tx,
            y + h - 22.0,
            if current {
                login_accent()
            } else {
                login_muted()
            },
            &fitted_detail,
        );
        if current {
            ui.icon(
                Icon::Check,
                x + w - 32.0,
                y + (h - 18.0) * 0.5,
                18.0,
                login_accent(),
            );
        }
        targets.push(([x, y, w, h], action));
    }

    pub fn draw(
        &self,
        ui: &mut Ui,
        targets: &mut Vec<([f32; 4], Action)>,
        offline_name: &str,
        editing: Option<&str>,
        modal_anim: f32,
    ) {
        targets.clear();
        let modal_t = modal_anim.clamp(0.2, 1.0);
        let scale_in = 0.95 + 0.05 * modal_t;
        let w = (ui.w - 24.0).min(620.0) * scale_in;
        let h = (ui.h - 20.0).min(600.0) * scale_in;
        let x = (ui.w - w) * 0.5;
        let mut y = (ui.h - h) * 0.5 + (1.0 - modal_t) * 14.0;
        if editing.is_some()
            && let Some(bottom_px) = crate::native_ime::viewport_bottom()
        {
            let ime_top_dp = bottom_px as f32 / ui.density;
            if ime_top_dp < ui.h - 16.0 {
                y = y.min((ime_top_dp - h - 8.0).max(6.0));
            }
        }
        let theme = horizon_client::ui_theme::active_theme();
        ui.fill(
            0.0,
            0.0,
            ui.w,
            ui.h,
            color::with_alpha(theme.bg_solid, 0.65 * modal_t),
        );
        ui.rounded(
            x + 2.0,
            y + 8.0,
            w,
            h,
            10.0,
            color::hex(0x000000, (110.0 * modal_t) as u8),
        );
        ui.rounded(x, y, w, h, 10.0, theme.bg_solid);
        ui.stroke_rounded(x, y, w, h, 10.0, 2.0, login_border_strong());

        let (title, subtitle): (&str, String) = if self.providers {
            ("الحسابات", "اختر طريقة اللعب".into())
        } else if self.choosing {
            let line = if let Some(name) = &self.profile {
                if self.signed_in {
                    format!("مسجّل الدخول باسم {name} عبر {}", self.provider_name())
                } else {
                    format!("يلزم تسجيل الدخول باسم {name}")
                }
            } else {
                "اختر حسابًا أو العب دون اتصال".into()
            };
            ("حساباتك", line)
        } else if self.ely {
            (
                "حساب Ely.by",
                "تُرسل بيانات الدخول إلى authserver.ely.by فقط".into(),
            )
        } else if self.offline {
            (
                "ملف لاعب دون اتصال",
                "اسم محلي للعب الفردي وشبكة LAN".into(),
            )
        } else {
            let line = if let Some(name) = &self.profile {
                if self.signed_in {
                    format!("مسجّل الدخول باسم {name}")
                } else {
                    format!("سجّل الدخول لاستخدام {name}")
                }
            } else {
                "حساب Xbox وملف Minecraft الشخصي".into()
            };
            ("حساب Microsoft", line)
        };
        if !self.providers {
            let back = [x + 16.0, y + 14.0, 44.0, 44.0];
            ui.rounded(
                back[0],
                back[1],
                back[2],
                back[3],
                8.0,
                login_surface_high(),
            );
            ui.stroke_rounded(
                back[0],
                back[1],
                back[2],
                back[3],
                8.0,
                2.0,
                login_border(),
            );
            ui.icon(
                Icon::ArrowLeft,
                back[0] + 13.0,
                back[1] + 13.0,
                18.0,
                login_text(),
            );
            targets.push((back, Action::Account));
        }
        let close = [x + w - 60.0, y + 14.0, 44.0, 44.0];
        ui.rounded(
            close[0],
            close[1],
            close[2],
            close[3],
            8.0,
            login_surface_high(),
        );
        ui.stroke_rounded(
            close[0],
            close[1],
            close[2],
            close[3],
            8.0,
            2.0,
            login_border(),
        );
        ui.icon(
            Icon::Close,
            close[0] + 13.0,
            close[1] + 13.0,
            18.0,
            login_text(),
        );
        targets.push((close, Action::CloseLogin));
        let text_x = if self.providers { x + 20.0 } else { x + 70.0 };
        let title_max_w = (x + w - 72.0 - text_x).max(70.0);
        let fitted_title = ui.fit_text(Face::SemiBold, 20.0, title, title_max_w);
        ui.text(Face::SemiBold, 20.0, text_x, y + 14.0, login_text(), &fitted_title);
        let fitted = ui.fit_text(Face::Regular, 12.5, &subtitle, title_max_w);
        ui.text(
            Face::Regular,
            12.5,
            text_x,
            y + 42.0,
            login_muted(),
            &fitted,
        );
        ui.rounded(x + 20.0, y + 70.0, w - 40.0, 2.0, 1.0, login_border());

        let content_y = y + 84.0;
        let footer_h = 44.0;
        let footer_y = y + h - footer_h - 14.0;
        let content_h = (footer_y - 10.0 - content_y).max(60.0);
        let gap = 8.0;
        let field_h = ((content_h - 58.0) / 3.0 - gap).clamp(46.0, 54.0);

        if self.providers {
            let gap = 12.0;
            let cw = ((w - 40.0 - gap) * 0.5).max(120.0);
            let ch = ((content_h - gap) * 0.5).clamp(88.0, 108.0);
            let emerald = login_accent();
            let diamond = login_diamond();
            let slate = login_muted();
            for (i, (label, note, action, mark, badge_col)) in [
                (
                    "Microsoft",
                    "Xbox وMinecraft",
                    Action::MicrosoftAccount,
                    "M",
                    emerald,
                ),
                ("Ely.by", "مصادقة بديلة و2FA", Action::ElySignIn, "E", diamond),
                (
                    "دون اتصال",
                    "اللعب المحلي وعبر LAN",
                    Action::OfflineAccount,
                    "O",
                    slate,
                ),
                (
                    "الحسابات المحفوظة",
                    "تبديل الحساب",
                    Action::SavedAccounts,
                    "S",
                    emerald,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let cx = x + 20.0 + (i % 2) as f32 * (cw + gap);
                let cy = content_y + (i / 2) as f32 * (ch + gap);
                ui.rounded(cx, cy, cw, ch, 8.0, login_surface());
                ui.stroke_rounded(
                    cx,
                    cy,
                    cw,
                    ch,
                    8.0,
                    2.0,
                    if i < 2 {
                        color::with_alpha(badge_col, 0.55)
                    } else {
                        login_border()
                    },
                );
                ui.rounded(
                    cx + 14.0,
                    cy + 12.0,
                    34.0,
                    34.0,
                    6.0,
                    color::with_alpha(badge_col, 0.18),
                );
                ui.stroke_rounded(
                    cx + 14.0,
                    cy + 12.0,
                    34.0,
                    34.0,
                    6.0,
                    2.0,
                    color::with_alpha(badge_col, 0.65),
                );
                let mw = ui.measure(Face::SemiBold, 16.0, mark);
                ui.text(
                    Face::SemiBold,
                    16.0,
                    cx + 14.0 + (34.0 - mw) * 0.5,
                    cy + 20.0,
                    badge_col,
                    mark,
                );
                let label_fit = ui.fit_text(Face::SemiBold, 15.0, label, cw - 28.0);
                ui.text(
                    Face::SemiBold,
                    15.0,
                    cx + 14.0,
                    cy + 52.0,
                    login_text(),
                    &label_fit,
                );
                let note = ui.fit_text(Face::Regular, 12.0, note, cw - 28.0);
                ui.text(
                    Face::Regular,
                    12.0,
                    cx + 14.0,
                    cy + 71.0,
                    login_muted(),
                    &note,
                );
                targets.push(([cx, cy, cw, ch], action));
            }
            button(
                ui,
                targets,
                [x + 20.0, footer_y, w - 40.0, footer_h],
                "إغلاق",
                Action::CloseLogin,
                false,
            );
            return;
        }

        if self.choosing {
            let row_gap = 8.0;
            let max_rows = ((content_h + row_gap) / (46.0 + row_gap)).floor().clamp(2.0, 4.0) as usize;
            let row_h = ((content_h - (max_rows.saturating_sub(1)) as f32 * row_gap) / max_rows as f32)
                .clamp(46.0, 58.0);
            let offline_current = self.profile.is_none();
            let offline_label = if offline_name.trim().is_empty() {
                "لاعب دون اتصال"
            } else {
                offline_name
            };
            self.account_row(
                ui,
                targets,
                [x + 20.0, content_y, w - 40.0, row_h],
                offline_label,
                "ملف لاعب دون اتصال",
                offline_current,
                Action::SelectOffline,
            );
            for (row, (index, account)) in self
                .saved_accounts
                .iter()
                .enumerate()
                .skip(self.account_offset)
                .take(max_rows.saturating_sub(1))
                .enumerate()
            {
                let detail = if account.provider == account::Provider::Ely {
                    "Ely.by"
                } else {
                    "Microsoft"
                };
                let current = self.profile.as_deref() == Some(account.name.as_str());
                let cy = content_y + (row + 1) as f32 * (row_h + row_gap);
                self.account_row(
                    ui,
                    targets,
                    [x + 20.0, cy, w - 40.0, row_h],
                    &account.name,
                    detail,
                    current,
                    Action::SelectAccount(index),
                );
            }
            let nav = 44.0;
            button(
                ui,
                targets,
                [x + 20.0, footer_y, nav, footer_h],
                "<",
                Action::SavedPage(false),
                false,
            );
            button(
                ui,
                targets,
                [x + 20.0 + nav + 8.0, footer_y, nav, footer_h],
                ">",
                Action::SavedPage(true),
                false,
            );
            let after = x + 20.0 + 2.0 * (nav + 8.0) + 6.0;
            let rest = (x + w - 20.0 - after).max(120.0);
            let add_w = (rest - 8.0) * 0.55;
            button(
                ui,
                targets,
                [after, footer_y, add_w, footer_h],
                "إضافة حساب",
                Action::AddAccount,
                false,
            );
            button(
                ui,
                targets,
                [after + add_w + 8.0, footer_y, rest - add_w - 8.0, footer_h],
                "تم",
                Action::CloseLogin,
                true,
            );
            return;
        }

        if self.ely {
            for (i, (name, label, value, secret, placeholder)) in [
                (
                    "ely_username",
                    "اسم المستخدم أو البريد الإلكتروني",
                    self.username.as_str(),
                    false,
                    "اسم المستخدم أو البريد الإلكتروني",
                ),
                (
                    "ely_password",
                    "كلمة المرور",
                    self.password.as_str(),
                    true,
                    "كلمة المرور",
                ),
                (
                    "ely_otp",
                    "رمز التحقق الثنائي",
                    self.otp.as_str(),
                    true,
                    "اختياري",
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let fy = content_y + i as f32 * (field_h + gap);
                let display = if secret {
                    "*".repeat(value.chars().count().min(40))
                } else {
                    value.to_owned()
                };
                let focused = editing == Some(name);
                ui.text_field(
                    x + 20.0,
                    fy,
                    w - 40.0,
                    field_h,
                    label,
                    &display,
                    placeholder,
                    focused,
                );
                targets.push(([x + 20.0, fy, w - 40.0, field_h], Action::Field(name)));
            }
            if editing.is_some_and(|field| field.starts_with("ely_")) {
                button(
                    ui,
                    targets,
                    [x + 20.0, footer_y, w - 40.0, footer_h],
                    "إنهاء التعديل",
                    Action::FinishNameEdit,
                    true,
                );
                return;
            }
            let note_y = content_y + 3.0 * (field_h + gap) + 4.0;
            let banner_avail = (footer_y - 10.0 - note_y).max(0.0);
            if !self.message.is_empty() && banner_avail >= 36.0 {
                status_banner(
                    ui,
                    x + 20.0,
                    note_y,
                    w - 40.0,
                    banner_avail.min(54.0),
                    &self.message,
                    is_error_message(&self.message),
                );
            } else if self.message.is_empty() && banner_avail >= 24.0 {
                let hint = ui.fit_text(
                    Face::Regular,
                    12.0,
                    "اترك رمز التحقق الثنائي فارغًا ما لم تكن ميزة 2FA مفعّلة في Ely.by.",
                    w - 40.0,
                );
                ui.text(Face::Regular, 12.0, x + 20.0, note_y + 4.0, login_muted(), &hint);
            }
            let back_w = ((w - 48.0) * 0.34).clamp(96.0, 150.0);
            button(
                ui,
                targets,
                [x + 20.0, footer_y, back_w, footer_h],
                "رجوع",
                Action::Account,
                false,
            );
            button(
                ui,
                targets,
                [x + 28.0 + back_w, footer_y, w - 48.0 - back_w, footer_h],
                if self.pending() {
                    "جارٍ تسجيل الدخول..."
                } else {
                    "تسجيل الدخول إلى Ely.by"
                },
                Action::SubmitEly,
                true,
            );
            return;
        }

        if self.offline {
            let focused = editing == Some("name");
            ui.text_field(
                x + 20.0,
                content_y,
                w - 40.0,
                58.0,
                "اسم اللاعب",
                offline_name,
                "أدخل اسمًا",
                focused,
            );
            targets.push(([x + 20.0, content_y, w - 40.0, 58.0], Action::Field("name")));
            let count = format!("{}/16 حرفًا", offline_name.chars().count());
            ui.text(
                Face::Regular,
                12.0,
                x + 20.0,
                content_y + 66.0,
                login_muted(),
                &count,
            );
            ui.hint_line(
                x + 20.0,
                content_y + 88.0,
                w - 40.0,
                "هذا الاسم محلي وليس هوية للعب عبر الإنترنت.",
                login_muted(),
            );
            if focused {
                button(
                    ui,
                    targets,
                    [x + 20.0, footer_y, w - 40.0, footer_h],
                    "إنهاء التعديل",
                    Action::FinishNameEdit,
                    true,
                );
                return;
            }
            let back_w = ((w - 48.0) * 0.34).clamp(96.0, 150.0);
            button(
                ui,
                targets,
                [x + 20.0, footer_y, back_w, footer_h],
                "رجوع",
                Action::Account,
                false,
            );
            button(
                ui,
                targets,
                [x + 28.0 + back_w, footer_y, w - 48.0 - back_w, footer_h],
                "استخدام حساب دون اتصال",
                Action::SelectOffline,
                true,
            );
            return;
        }

        // Microsoft
        let card_h = 86.0;
        let card = [x + 20.0, content_y, w - 40.0, card_h];
        ui.rounded(card[0], card[1], card[2], card[3], 8.0, login_surface());
        ui.stroke_rounded(
            card[0],
            card[1],
            card[2],
            card[3],
            8.0,
            2.0,
            if self.signed_in {
                login_accent()
            } else {
                login_border_strong()
            },
        );
        let display_name = self.profile.as_deref().unwrap_or(offline_name);
        ui.avatar_head_2d(card[0] + 14.0, card[1] + 15.0, 56.0, display_name);
        let name_x = card[0] + 84.0;
        let fitted = ui.fit_text(Face::SemiBold, 17.0, display_name, card[2] - 100.0);
        ui.text(
            Face::SemiBold,
            17.0,
            name_x,
            card[1] + 13.0,
            login_text(),
            &fitted,
        );
        let status = self.status(offline_name);
        let fitted = ui.fit_text(Face::Regular, 12.5, &status, card[2] - 100.0);
        ui.text(
            Face::Regular,
            12.5,
            name_x,
            card[1] + 39.0,
            if self.signed_in {
                login_accent()
            } else {
                login_muted()
            },
            &fitted,
        );
        ui.text(
            Face::Regular,
            12.0,
            name_x,
            card[1] + 60.0,
            login_muted(),
            if self.signed_in {
                "Microsoft · متصل"
            } else {
                "Microsoft · غير متصل"
            },
        );

        let sec_footer_y = footer_y - footer_h - 8.0;
        let mut row_y = content_y + card_h + 12.0;
        if let Some(SignInState::Code(code)) = &self.state {
            let code_h = 84.0;
            ui.rounded(
                x + 20.0,
                row_y,
                w - 40.0,
                code_h,
                8.0,
                login_surface_high(),
            );
            ui.stroke_rounded(x + 20.0, row_y, w - 40.0, code_h, 8.0, 2.0, login_accent());
            ui.text(
                Face::SemiBold,
                12.0,
                x + 34.0,
                row_y + 11.0,
                login_accent(),
                "رمز تسجيل الدخول",
            );
            ui.text(
                Face::SemiBold,
                28.0,
                x + 34.0,
                row_y + 32.0,
                login_text(),
                &code.user_code,
            );
            row_y += code_h + 10.0;
            let half = (w - 52.0) * 0.5;
            if row_y + footer_h <= sec_footer_y - 6.0 {
                button(
                    ui,
                    targets,
                    [x + 20.0, row_y, half, footer_h],
                    "نسخ الرمز",
                    Action::CopyLoginCode,
                    false,
                );
                button(
                    ui,
                    targets,
                    [x + 32.0 + half, row_y, half, footer_h],
                    "فتح المتصفح",
                    Action::LoginLink,
                    false,
                );
                row_y += footer_h + 8.0;
            }
        } else {
            let text = if self.signed_in {
                "حسابك محفوظ على هذا الجهاز، وتتجدد الجلسات تلقائيًا."
            } else {
                "سجّل الدخول عبر متصفح Microsoft؛ لن يطّلع هذا التطبيق على كلمة مرورك."
            };
            row_y = paragraph(ui, x + 20.0, row_y, w - 40.0, text, login_muted(), 2) + 8.0;
        }
        let message = if matches!(&self.state, Some(SignInState::Starting)) {
            "جارٍ طلب رمز تسجيل الدخول..."
        } else {
            self.message.as_str()
        };
        if !message.is_empty() && row_y + 36.0 <= sec_footer_y - 6.0 {
            let avail_banner = (sec_footer_y - 8.0 - row_y).min(54.0);
            status_banner(
                ui,
                x + 20.0,
                row_y,
                w - 40.0,
                avail_banner,
                message,
                is_error_message(message),
            );
            row_y += avail_banner + 8.0;
        }
        if self.message.contains("not approved by Mojang") && row_y + footer_h <= sec_footer_y - 6.0
        {
            button(
                ui,
                targets,
                [x + 20.0, row_y, w - 40.0, footer_h],
                "طلب الموافقة على Minecraft API",
                Action::ReviewApp,
                false,
            );
        }
        let (label, action) = if matches!(&self.state, Some(SignInState::Code(_))) {
            ("نسخ الرمز وفتح المتصفح", Action::LoginLink)
        } else if self.pending() {
            ("إعادة بدء تسجيل الدخول بالمتصفح", Action::SignIn)
        } else if self.signed_in {
            ("تبديل حساب Microsoft", Action::SignIn)
        } else {
            ("تسجيل الدخول عبر المتصفح", Action::SignIn)
        };
        button(
            ui,
            targets,
            [x + 20.0, footer_y, w - 40.0, footer_h],
            label,
            action,
            true,
        );
        let half = (w - 52.0) * 0.5;
        button(
            ui,
            targets,
            [x + 20.0, sec_footer_y, half, footer_h],
            "رمز الجهاز",
            Action::DeviceSignIn,
            false,
        );
        let (second_label, second_action) = if self.pending() {
            ("إلغاء", Action::CancelLogin)
        } else if self.profile.is_some() {
            ("تسجيل الخروج", Action::SignOut)
        } else {
            ("رجوع", Action::Account)
        };
        button(
            ui,
            targets,
            [x + 32.0 + half, sec_footer_y, half, footer_h],
            second_label,
            second_action,
            false,
        );
    }
}

impl Drop for Login {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.cancel();
        }
    }
}

fn is_error_message(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("error")
        || lower.contains("failed")
        || lower.contains("invalid")
        || lower.contains("could not")
        || lower.contains("cannot")
        || lower.contains("denied")
        || lower.contains("not approved")
        || lower.contains("register our microsoft")
        || lower.contains("expired")
        || lower.contains("timed out")
        || lower.contains("incorrect")
        || lower.contains("wrong")
        || message.contains("تعذّر")
        || message.contains("فشل")
        || message.contains("رفض")
        || message.contains("منته")
        || message.contains("غير متاح")
        || message.contains("كثيرة")
}

fn status_banner(ui: &mut Ui, x: f32, y: f32, w: f32, h: f32, message: &str, is_error: bool) {
    let tone = if is_error {
        login_danger()
    } else if message.to_ascii_lowercase().contains("two-factor")
        || message.to_ascii_lowercase().contains("2fa")
        || message.to_ascii_lowercase().contains("totp")
    {
        login_diamond()
    } else {
        login_accent()
    };
    ui.rounded(x, y, w, h, 8.0, color::with_alpha(tone, 0.16));
    ui.stroke_rounded(x, y, w, h, 8.0, 2.0, color::with_alpha(tone, 0.85));
    let lines = if h >= 46.0 { 2 } else { 1 };
    let text_y = if lines == 1 {
        y + (h - 14.0) * 0.5
    } else {
        y + 8.0
    };
    paragraph(ui, x + 12.0, text_y, (w - 24.0).max(40.0), message, login_text(), lines);
}

fn paragraph(ui: &mut Ui, x: f32, y: f32, w: f32, text: &str, tone: u32, max_lines: usize) -> f32 {
    let limit = (w / 6.8).max(16.0) as usize;
    let mut line = String::new();
    let mut row = 0usize;
    for word in text.split_whitespace() {
        if !line.is_empty() && line.len() + word.len() + 1 > limit {
            ui.text(Face::Regular, 12.5, x, y + row as f32 * 18.0, tone, &line);
            row += 1;
            line.clear();
            if row >= max_lines {
                break;
            }
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if row < max_lines && !line.is_empty() {
        ui.text(Face::Regular, 12.5, x, y + row as f32 * 18.0, tone, &line);
        row += 1;
    }
    y + row as f32 * 18.0
}
