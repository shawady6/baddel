<div align="center">

<img src="docs/assets/og.png" alt="Baddel · بدّل" width="720">

[![Download](https://img.shields.io/badge/Download-Baddel--Setup.exe-0f766e?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/shawady6/baddel/raw/main/docs/downloads/rust/Baddel-Setup.exe)
[![Website](https://img.shields.io/badge/Website-live_demo-2563eb?style=for-the-badge)](https://shawady6.github.io/baddel/)

<img src="docs/assets/demo.gif" alt="hgsghl ugd;l becomes السلام عليكم" width="520">

</div>

<div dir="rtl" align="right">

## بدّل · Baddel

**كتبت عربي وانت على كيبورد إنجليزي؟ اضغط `Ctrl+Shift+X` والكلام يتصلّح.**

برنامج ويندوز صغير وسريع (مكتوب بـ Rust) بيشتغل في أي برنامج: وورد، المتصفح، الشات، حتى شريط العنوان.

| اللي اتكتب | بعد الضغط |
|:--|:--|
| `hgsghl ugd;l` | السلام عليكم |
| `اثممخ` | `hello` |

### بيعمل إيه

- **بيحوّل الاتجاهين** عربي ← إنجليزي وإنجليزي ← عربي، وفي الوضع التلقائي كل كلمة بتتحوّل حسب لغتها.
- **من غير تحديد:** بيحوّل آخر كلمة، أو آخر كلمات كتبتها بنفس اللغة.
- **تراجع:** ضغطة تانية بترجّع الكلام زي ما كان.
- **اختصار بتختاره:** اضغط الأزرار اللي عاوزها في الإعدادات وهتتسجل (Ctrl وAlt وShift وWin).
- **أرقام هندية (اختياري):** اختصار تاني منفصل `Ctrl+Alt+H` بيحوّل `2026` ↔ `٢٠٢٦` للنص المحدد. الاختصار العادي مابيلمسش الأرقام. تقدر تغيّره أو تقفله من الإعدادات.
- **اختصارات نصية (Snippets):** اكتب `email` واضغط `Ctrl+Alt+E` تتحوّل لإيميلك الكامل. بتحدد الكلمات والنصوص من «Edit list» في الإعدادات. بتفهم الكلمة حتى لو كتبتها بلغة الكيبورد الغلط، وتدعم `{date}` و`{time}`.
- **تبديل الأزرار (اختياري):** من «Key remap» تخلّي زرار يكتب حرف معين (زي `@` على زرار ط في العربي بس) أو تبدّل مكان زرارين، لكل لغة لوحدها. مقفول لحد ما تفعّله.
- **واجهة عربي أو إنجليزي:** النوافذ والقوايم بتتبع لغة ويندوز، العربي من اليمين للشمال والإنجليزي من الشمال لليمين، وتقدر تغيّرها من الإعدادات.
- **اختياري:** يبدّل لغة الكيبورد بعد التحويل، ويفتح مع ويندوز.
- **بيحافظ على الكليب بورد** بتاعك زي ما كان.

### التحميل

1. [حمّل Baddel-Setup.exe](https://github.com/shawady6/baddel/raw/main/docs/downloads/rust/Baddel-Setup.exe) وشغّله.
2. لو ويندوز طلّع تحذير: **More info ← Run anyway** (البرنامج لسه من غير توقيع رقمي).
3. دبل كليك على الأيقونة جنب الساعة للإعدادات.

ولو عاوزه من غير تثبيت: [baddel.exe](https://github.com/shawady6/baddel/raw/main/docs/downloads/rust/baddel.exe) بيشتغل مباشرة.

### ملحوظات

- مفيش أي اتصال بالإنترنت ولا جمع بيانات. التفاصيل في [PRIVACY.md](PRIVACY.md).
- بعض برامج مكافحة الفيروسات بتشك في أي برنامج بيحاكي الكيبورد. الكود مفتوح وتقدر تراجعه.
- لو لقيت مشكلة: [بلّغ هنا](https://github.com/shawady6/baddel/issues).

</div>

---

## English

**Typed Arabic on an English keyboard (or the reverse)? Press `Ctrl+Shift+X` and it's fixed.**

A small, fast Windows app (written in Rust) that works in any program: Word, browsers, chat apps, even the address bar.

### Features

- **Both directions**, Arabic → English and English → Arabic. In Auto mode each word is converted by its own language.
- **Nothing selected?** It converts the last word, or the last words you typed in the same language.
- **Undo:** press the shortcut again to put the text back.
- **Your own shortcut:** press the keys you want in Settings and they are recorded (Ctrl, Alt, Shift, Win).
- **Hindi digits (optional):** a separate shortcut, `Ctrl+Alt+H`, turns `2026` ↔ `٢٠٢٦` in the selected text. The main shortcut never touches digits. Change or turn it off in Settings.
- **Snippets:** type `email`, press `Ctrl+Alt+E`, and it becomes your full address. Manage the list from Settings > Edit list. It understands the trigger even if typed with the wrong keyboard language, and supports `{date}` and `{time}`.
- **Key remap (optional):** make a key type a specific character (like `@` on the Arabic ط key, Arabic only) or swap two keys, per language. Off until you turn it on.
- **Arabic or English interface:** windows and menus follow your Windows language (right-to-left for Arabic) and can be changed in Settings.
- **Optional:** switch the keyboard language after converting, start with Windows.
- **Your clipboard is restored** after every conversion.

### Download

1. [Download Baddel-Setup.exe](https://github.com/shawady6/baddel/raw/main/docs/downloads/rust/Baddel-Setup.exe) and run it.
2. If Windows shows a warning: **More info → Run anyway** (the app isn't code-signed yet).
3. Double-click the tray icon for settings.

No install needed? [baddel.exe](https://github.com/shawady6/baddel/raw/main/docs/downloads/rust/baddel.exe) runs on its own.

### Notes

- No network access, no data collection. See [PRIVACY.md](PRIVACY.md).
- Some antivirus tools distrust any program that simulates keystrokes. The code is open for you to review.
- Found a problem? [Open an issue](https://github.com/shawady6/baddel/issues).

---

<details>
<summary>For developers</summary>

```text
desktop/rust/   the app (Rust, Win32): src/core.rs is the platform-independent logic
docs/           website (GitHub Pages) and the downloads
scripts/        gen_rust.js generates the conversion tables
tests/          node tests/test_logic.js
```

```bash
cd desktop/rust && cargo test        # logic tests run on any OS
```

The Windows build and installer are produced by `.github/workflows/windows.yml` (run it with `publish=true` to commit the build to `docs/downloads/rust/`).

</details>

[MIT](LICENSE) © Ibrahim
