//! The system clipboard. egui cannot reach Android's, so go through Java.

#[cfg(target_os = "android")]
pub(crate) fn set(_ctx: &egui::Context, text: &str) {
    use jni::objects::{JObject, JValue};
    use jni::{jni_sig, jni_str};
    let done = crate::android_save::with_activity(|env, activity| {
        let name = env.new_string("clipboard")?;
        let manager = env
            .call_method(
                activity,
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(&name)],
            )?
            .l()?;
        let label = JObject::from(env.new_string("Ainsoft")?);
        let body = JObject::from(env.new_string(text)?);
        let clip = env
            .call_static_method(
                jni_str!("android/content/ClipData"),
                jni_str!("newPlainText"),
                jni_sig!(
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;"
                ),
                &[JValue::Object(&label), JValue::Object(&body)],
            )?
            .l()?;
        env.call_method(
            &manager,
            jni_str!("setPrimaryClip"),
            jni_sig!("(Landroid/content/ClipData;)V"),
            &[JValue::Object(&clip)],
        )?;
        Ok(())
    });
    if let Err(error) = done {
        log::warn!("copy failed: {error}");
    }
}

#[cfg(target_os = "android")]
pub(crate) fn get(_ctx: &egui::Context) -> String {
    use jni::objects::{JString, JValue};
    use jni::{jni_sig, jni_str};
    crate::android_save::with_activity(|env, activity| {
        let name = env.new_string("clipboard")?;
        let manager = env
            .call_method(
                activity,
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(&name)],
            )?
            .l()?;
        let clip = env
            .call_method(
                &manager,
                jni_str!("getPrimaryClip"),
                jni_sig!("()Landroid/content/ClipData;"),
                &[],
            )?
            .l()?;
        if clip.is_null() {
            return Ok(String::new());
        }
        let item = env
            .call_method(
                &clip,
                jni_str!("getItemAt"),
                jni_sig!("(I)Landroid/content/ClipData$Item;"),
                &[JValue::Int(0)],
            )?
            .l()?;
        let chars = env
            .call_method(
                &item,
                jni_str!("coerceToText"),
                jni_sig!("(Landroid/content/Context;)Ljava/lang/CharSequence;"),
                &[JValue::Object(activity)],
            )?
            .l()?;
        let text = env
            .call_method(
                &chars,
                jni_str!("toString"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let text = env.cast_local::<JString>(text)?;
        text.try_to_string(env)
    })
    .unwrap_or_default()
}

/// Desktop builds keep the text inside the app as well.
#[cfg(not(target_os = "android"))]
pub(crate) fn set(ctx: &egui::Context, text: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("ae_clip"), text.to_string()));
    ctx.copy_text(text.to_string());
}

#[cfg(not(target_os = "android"))]
pub(crate) fn get(ctx: &egui::Context) -> String {
    ctx.data_mut(|d| d.get_temp(egui::Id::unique("ae_clip")))
        .unwrap_or_default()
}
