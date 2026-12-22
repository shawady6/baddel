//! Arabic translations of the app's windows and menus. English is the key, anything missing
//! simply stays in English.

pub const AR: &[(&str, &str)] = &[
    // tray menu
    ("Settings...", "الإعدادات..."),
    ("Snippets...", "الاختصارات النصية..."),
    ("Key remap...", "تبديل الأزرار..."),
    ("Enabled", "مفعّل"),
    ("Direction", "الاتجاه"),
    ("Shortcut", "الاختصار"),
    ("Auto (word by word)", "تلقائي (كلمة كلمة)"),
    ("Arabic -> English", "عربي ← إنجليزي"),
    ("English -> Arabic", "إنجليزي ← عربي"),
    ("Custom: edit the settings file...", "مخصص: عدّل ملف الإعدادات..."),
    ("Convert the last word when nothing is selected", "حوّل آخر كلمة لو مفيش تحديد"),
    ("Switch the keyboard language after converting", "بدّل لغة الكيبورد بعد التحويل"),
    ("Start with Windows", "التشغيل مع ويندوز"),
    ("Reload settings file", "إعادة تحميل ملف الإعدادات"),
    ("Website", "الموقع"),
    ("Exit", "خروج"),
    // notifications
    ("{} ({}) is already used by another program. Pick another one in Settings.", "{} ({}) مستخدم في برنامج تاني. اختار غيره من الإعدادات."),
    ("The {} in the settings file is not valid.", "{} في ملف الإعدادات مش صالح."),
    ("Could not change the Start with Windows setting.", "ماقدرتش أغيّر إعداد التشغيل مع ويندوز."),
    ("Settings reloaded. Shortcut: {}", "اتحمّلت الإعدادات. الاختصار: {}"),
    ("Shortcut is now {}", "الاختصار بقى {}"),
    ("shortcut", "الاختصار"),
    ("digits shortcut", "اختصار الأرقام"),
    ("snippets shortcut", "اختصار النصوص"),
    // settings window
    ("Baddel - Settings", "Baddel - الإعدادات"),
    ("Language:", "اللغة:"),
    ("Auto", "تلقائي"),
    ("Shortcut:", "الاختصار:"),
    ("Digits \u{660}\u{661}\u{662}:", "أرقام \u{660}\u{661}\u{662}:"),
    ("Snippets:", "النصوص:"),
    ("Edit list...", "تعديل القائمة..."),
    ("Key remap", "تبديل الأزرار"),
    ("Convert the text before the caret when nothing is selected", "حوّل النص اللي قبل المؤشر لو مفيش تحديد"),
    ("Last word only", "آخر كلمة بس"),
    ("Last words in the same language", "آخر كلمات بنفس اللغة"),
    ("Try it", "جرّبها"),
    ("Save", "حفظ"),
    ("Cancel", "إلغاء"),
    ("Close", "إغلاق"),
    ("OK  {}", "تمام  {}"),
    ("Click the box and press the keys", "دوس على الخانة واضغط الأزرار"),
    ("Off  (press the keys to turn on)", "مقفول  (اضغط الأزرار لتفعيله)"),
    ("Off", "مقفول"),
    ("OK", "تمام"),
    ("Press the keys", "اضغط الأزرار"),
    ("The shortcut is not valid.\nUse modifiers plus a key, for example Ctrl+Shift+X.", "الاختصار مش صالح.\nاستخدم Ctrl أو Alt أو Shift مع زرار، مثلاً Ctrl+Shift+X."),
    ("The digits shortcut is not valid.\nPress the keys you want, or press Backspace to turn it off.", "اختصار الأرقام مش صالح.\nاضغط الأزرار اللي عاوزها، أو Backspace لقفله."),
    ("The digits shortcut must be different from the main shortcut.", "اختصار الأرقام لازم يختلف عن الاختصار الأساسي."),
    ("The snippets shortcut is not valid.\nPress the keys you want, or press Backspace to turn it off.", "اختصار النصوص مش صالح.\nاضغط الأزرار اللي عاوزها، أو Backspace لقفله."),
    ("The snippets shortcut must be different from the other shortcuts.", "اختصار النصوص لازم يختلف عن الاختصارات التانية."),
    // snippets window
    ("Baddel - Snippets", "Baddel - الاختصارات النصية"),
    ("Trigger (what you type):", "الكلمة (اللي بتكتبها):"),
    ("Text it turns into:", "النص اللي تتحول له:"),
    ("You can use {date} and {time}. Typing the trigger with the wrong keyboard language works too.", "تقدر تستخدم {date} و{time}. والكلمة بتشتغل حتى لو كتبتها بلغة الكيبورد الغلط."),
    ("New", "جديد"),
    ("Delete", "حذف"),
    ("Press Ctrl+Alt+E after typing a trigger.", "اكتب الكلمة واضغط الاختصار."),
    ("Type the trigger word first (for example: email).", "اكتب الكلمة الأول (مثلاً: email)."),
    // key remap window
    ("Baddel - Key remap", "Baddel - تبديل الأزرار"),
    ("Turn key remapping on", "تفعيل تبديل الأزرار"),
    ("New rule", "قاعدة جديدة"),
    ("All languages", "كل اللغات"),
    ("Arabic only", "عربي بس"),
    ("English only", "إنجليزي بس"),
    ("Shift or not", "بـ Shift أو من غيره"),
    ("Only with Shift", "مع Shift بس"),
    ("Only without Shift", "من غير Shift بس"),
    ("Shift:", "Shift:"),
    ("When I press this key:", "لما أضغط الزرار ده:"),
    ("(click the box, then press the key)", "(دوس على الخانة وبعدين اضغط الزرار)"),
    ("Type this text:", "اكتب النص ده:"),
    ("Act as this key:", "اتصرف كالزرار ده:"),
    ("Swap both ways", "بدّل الاتنين"),
    ("Add rule", "إضافة قاعدة"),
    ("Delete selected rule", "حذف القاعدة المحددة"),
    ("Arabic", "عربي"),
    ("English", "إنجليزي"),
    ("types", "بيكتب"),
    ("acts as", "بيتصرف كـ"),
    ("Click the first box and press the key you want to change.", "دوس على الخانة الأولى واضغط الزرار اللي عاوز تغيّره."),
    ("Type the text this key should produce (for example: @).", "اكتب النص اللي الزرار هيكتبه (مثلاً: @)."),
    ("Click the second box and press the key it should act as.", "دوس على الخانة التانية واضغط الزرار اللي هيتصرف زيه."),
    ("Pick two different keys.", "اختار زرارين مختلفين."),
];

/// The Arabic text for `en` when `arabic` is true, otherwise `en` itself.
pub fn tr(arabic: bool, en: &str) -> String {
    if arabic {
        if let Some((_, a)) = AR.iter().find(|(k, _)| *k == en) {
            return a.to_string();
        }
    }
    en.to_string()
}

/// Like `tr`, then fills each `{}` with the next argument.
pub fn tf(arabic: bool, en: &str, args: &[&str]) -> String {
    let mut out = String::new();
    let template = tr(arabic, en);
    let mut it = args.iter();
    let mut rest = template.as_str();
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        out.push_str(it.next().copied().unwrap_or(""));
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_duplicates_and_matching_placeholders() {
        for (i, (k, v)) in AR.iter().enumerate() {
            assert!(!v.is_empty());
            assert_eq!(k.matches("{}").count(), v.matches("{}").count(), "{}", k);
            assert!(AR.iter().skip(i + 1).all(|(k2, _)| k2 != k), "duplicate key {}", k);
        }
    }

    #[test]
    fn translate_and_fill() {
        assert_eq!(tr(true, "Exit"), "خروج");
        assert_eq!(tr(false, "Exit"), "Exit");
        assert_eq!(tr(true, "not in the table"), "not in the table");
        assert_eq!(tf(false, "Shortcut is now {}", &["Ctrl+X"]), "Shortcut is now Ctrl+X");
        assert_eq!(tf(true, "Shortcut is now {}", &["Ctrl+X"]), "الاختصار بقى Ctrl+X");
    }
}
