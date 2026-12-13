# تخصيصات عبدالله على EffectCraft

هذا الفرع (`abdullah`) هو نسختي الشخصية من EffectCraft. لا يُرسل شيء منه إلى المشروع الأصلي.

## الفروع

| الفرع | وظيفته |
|---|---|
| `main` | مرآة نظيفة لـ `storytold/effectcraft`. لا يُكتب فيه أي تعديل، يستقبل التحديثات فقط. |
| `abdullah` | `main` + تعديلاتي. منه تُبنى النسخة التي أستخدمها. |

## إجراء التحديث (عند قول: «حدّثت البرنامج» أو «صدر تحديث»)

1. اجلب آخر نسخة من `storytold/effectcraft` (أو الإصدار المطلوب إن ذُكر رقمه) وحدّث بها `main` في الفورك `AboKaff/effectcraft`.
2. أعد تطبيق تعديلات `abdullah` فوق `main` الجديد (rebase)، تعديلاً تعديلاً حسب الجدول أدناه.
3. عند أي تعارض: احفظ **غرض** التعديل كما هو موصوف هنا، وأعد كتابته ليناسب الكود الجديد.
4. **قاعدة «أضافه المطوّرون»:** لكل تعديل في الجدول، تحقّق إن كان المطوّرون أضافوا شيئاً يشبهه رسمياً (العلامات في `personal/upstream-watch.tsv`، ثم بالمقارنة الفعلية). إن وُجد: **أخبر عبدالله أولاً** واشرح الفرق بين الرسمي وتعديله، ولا تحذف تعديله إلا بعد موافقته.
5. ابنِ وشغّل فحوص الحزم المتأثرة (`cargo xtask ci --affected`)، ثم ادفع `abdullah` (force-with-lease على هذا الفرع فقط).
6. حدّث سطر «آخر مزامنة» أدناه، واكتب لعبدالله: ماذا تغيّر في التحديث الرسمي، وأي تعديل احتاج تعديلاً، وإن تعطّل شيء.

## كيف أطوّر (سهل)

اكتب ملاحظاتك في تبويب «ملاحظات التطوير» في المحدّث، ثم «نسخ الملاحظات» ← «لشات جديد» والصقها في شات داخل مشروع EFFECT CRAFT. أو اكتب لـ Claude مباشرة ما تريده. هو:
1. لكل تعديل: يخمّن قبل البدء هل يؤثر في سرعة التحرير ويُثقل البرنامج، ويذكر الإيجابيات والسلبيات وينتظر موافقتك، ثم بعد البناء يقيس السرعة قبل التعديل وبعده (`effectcraft-cli bench --ops`). المحدّث يضيف هذا الطلب تلقائياً إلى الملاحظات المنسوخة (قسم «السرعة: قبل البناء وبعده»).
2. ينفّذ التعديل في فرع `abdullah` (إضافة في `personal/` إن أمكن، وإلا تعديل صغير في الكود في commit يبدأ بـ `personal:`).
3. يضيفه إلى جدول التعديلات هنا (مع علامته في `personal/upstream-watch.tsv` إن أمكن)، **وإلى `personal/NOTES.md`** (سجل التحديثات: الجديد، الإصلاحات، يحدث الآن، مخطط).
4. يدفع الفرع، فيبدأ البناء على GitHub تلقائياً، ويظهر لك التحديث في المحدّث لتثبّته متى شئت.

## البناء والتحديث التلقائي

- `.github/workflows/personal-build.yml`: يومياً (05:17 بتوقيت الإمارات)، وعند كل دفع إلى `abdullah`، وعند التشغيل اليدوي. يأخذ أحدث إصدار رسمي `vX.Y.Z` ويطبّق عليه تعديلات `abdullah` ويبني نسخة Windows، وينشرها في Releases باسم `<الإصدار>-abdullah.<sha>`.
- إذا تعارض تعديل مع الإصدار الجديد يفشل البناء، ويعرض المحدّث «اكتب لـ Claude: حدّثت البرنامج».
- `personal/updater/`: **محدّث EffectCraft** (Rust/egui، واجهة عربية). يعرض آخر نسخة رسمية وآخر نسخة مبنية والمثبّتة، ويثبّت بعد موافقتك فقط (مع التحقق من SHA-256)، ويضع اختصارات في قائمة ابدأ، ويتحقق عند بدء Windows إن فعّلت ذلك. التثبيت في `%LOCALAPPDATA%\Programs\EffectCraft Abdullah` (النسخة الرسمية في Program Files تبقى كما هي).
- **تنبيه «أضافه المطوّرون»:** قبل تطبيق تعديلاتك يفحص البناء النسخة الرسمية بـ `personal/upstream-watch.sh` (العلامات في `upstream-watch.tsv`). إن ظهرت علامة تعديل، يُكمل البناء ويكتبها في `build.json` (`overlap`)، فيعرض المحدّث تنبيهاً أصفر: «قد يكون المطوّرون أضافوا رسمياً ما يشبه تعديلك»، فاكتب لـ Claude: «حدّثت البرنامج».
- لوحات `personal/scriptui-panels/` تُنسخ تلقائياً إلى `%APPDATA%\EffectCraft\Scripts\ScriptUI Panels` عند التثبيت، وسكربتات الاختصارات (`personal/make-shortcut-scripts.sh`) إلى `%APPDATA%\EffectCraft\Scripts\Ease Lab`.

## التعديلات

| # | التعديل | الملفات | النوع | ملاحظات |
|---|---|---|---|---|
| 8 | **مساحات العمل (Workspaces)**: صفحة **Settings ▸ Workspaces**: حفظ ترتيب اللوحات الحالي باسم جديد، ولكل مساحة محفوظة: إعادة تسمية، و«تحديث» (يحفظ فيها الترتيب الحالي)، وحذف بتأكيد. مساحاتي تظهر دائماً في شريط مساحات العمل أعلى البرنامج (أقرب للزر »)، والجاهزة بعدها بحسب المكان، وكل جاهزة لها مربع «إظهار في الشريط» يخفيها منه فقط. قائمة » تعرض الكل. Window ▸ Workspace ▸ Edit Workspaces تفتح هذه الصفحة | `crates/ui-egui/src/panels/settings.rs` (`workspaces_ui`)، `crates/ui-egui/src/header.rs` (`workspace_tabs`، `workspace_menu`)، `crates/ui-egui/src/menus/frontend.rs`، `crates/ui-egui/src/{state,workspace_state}.rs`، `crates/ui-egui/src/workspace_state/legacy.rs`، `crates/ui-egui/src/panels/dialogs.rs`، `crates/engine/src/settings/prefs/dialog.rs`، `crates/engine/src/cmd/frontend.rs` | تعديل كود (`personal:`) | كل الأفعال أوامر: `window.saveWorkspaceAs {name}`، `window.saveWorkspace {name?}`، `window.editWorkspaces {name, rename / delete / showInBar}`. المخفيّة تُحفظ في `workspaces.json` في حقل `hidden` (يُكتب فقط إن وُجد شيء مخفي، فالنسخة الرسمية تقرأ الملف بلا مشكلة). لا تُحفظ تغييرات اللوحات تلقائياً: «تحديث» أو Save Changes فقط. إعادة التسمية إلى اسم موجود صارت تُرفض بدل أن تستبدل المساحة الأخرى. اختبار: `saved_workspaces_stay_in_the_bar_and_hidden_built_ins_leave_it` في `header.rs`. |
| 7 | **اختصارات Ease Lab و Null Chain**: تبويب **Rig** جديد في Ease Lab فيه **Null Chain**: يضيف Null فوق الطبقة المحددة عند نقطة ارتكازها (موضعها) ويجعله أباً لها ويحدده، فالضغطة التالية تضيف Null فوقه أباً له (Box ▸ Box Null 1 ▸ Box Null 2). ولأن لوحات ScriptUI لا تأخذ اختصارات، تُبنى ثلاثة سكربتات في File ▸ Scripts ▸ Ease Lab: **Apply** (Ctrl+Alt+Shift+G) و **Mirror** (Ctrl+Alt+Shift+M) و **Null Chain** (Ctrl+Alt+Shift+U)، تتغيّر من Edit ▸ Keyboard Shortcuts | `personal/scriptui-panels/Ease Lab.jsx`، `personal/make-shortcut-scripts.sh` (جديد)، `.github/workflows/personal-build.yml`، `personal/updater/src/{install,main}.rs`، `crates/engine/src/settings/shortcuts.rs` | إضافة + تعديل كود صغير (`personal:`) | السكربتات هي ملف اللوحة نفسه وفي أوله سطر `var __easeLabAction = "…"`، فالكود نسخة واحدة: عدّل `Ease Lab.jsx` فقط. تعمل بلا اللوحة: Apply و Mirror يستخدمان المنحنى والوضع والخيارات التي حفظتها اللوحة آخر مرة، و Mirror يطبّق فقط إن كان Auto مفعّلاً (مثل الزر)، واللوحة إن كانت مفتوحة تعرض المنحنى المعكوس ورسالة السكربت عند مرور المؤشر عليها أو عند ضغط أحد أزرارها (بلا مؤقّت، لأن كل دورة مؤقّت تعيد رسم اللوحة كلها). عدة طبقات محددة: Null واحد أب لها كلها. المحدّث ينسخ `Scripts/` إلى `%APPDATA%\EffectCraft\Scripts` عند التثبيت وعند فتحه. الاختصارات الافتراضية في `PERSONAL_SCRIPT_KEYS` (تعديل الكود الوحيد). |
| 6 | **لصق الصور (Ctrl+V)**: صورة في الحافظة (لقطة شاشة، صورة منسوخة من متصفح أو برنامج رسم) تُلصق مباشرة بلا File ▸ Import: تُحفظ PNG في مجلد `Pasted Images` بجانب ملف المشروع، وتُستورد وتُضاف طبقةً في التكوين المفتوح عند المؤشر (بلا تكوين مفتوح: لوحة Project فقط). مشروع لم يُحفظ بعد: تُحفظ في Settings ▸ Import ▸ Pasted Images Folder (افتراضياً `Documents\EffectCraft\Pasted Images`) | `crates/engine/src/cmd/paste_image.rs` (جديد)، `cmd.rs`، `settings/prefs/{sections,dialog}.rs`، `crates/ui-egui/src/menus/paste_image.rs` (جديد)، `menus.rs`، `menus/{shortcuts,invoke}.rs`، `dock_ui.rs`، `panels/settings.rs`، `docs/preferences.md` | تعديل كود (`personal:`) | الأمر `edit.pasteImage` (`{png: base64}`) يعمل عبر الأتمتة أيضاً، ولا يُسجَّل في السجل بالبيانات بل الاستيراد بمسار الملف. يعتمد على حدث `PasteImage` في نسخة egui الخاصة بالمشروع (يصل عند Ctrl+V حين تحمل الحافظة صورة بلا نص)؛ لذلك يعمل بالاختصار، لا بنقر Edit ▸ Paste من القائمة. لا تُستبدل صورة قديمة أبداً (Pasted Image 1، 2…). |
| 5 | **قاعدة «أضافه المطوّرون»**: البناء يفحص كل نسخة رسمية جديدة بحثاً عن تعديلاتي، والمحدّث ينبّهني | `personal/upstream-watch.tsv`، `upstream-watch.sh`، `.github/workflows/personal-build.yml`، `personal/updater/src/main.rs`، `net.rs` | إضافة | لا يلمس كود EffectCraft. أضف سطراً في `upstream-watch.tsv` لكل تعديل جديد، بنمط لا يطابق النسخة الرسمية الحالية. |
| 4 | **لون الأزرار (Accent Color)**: Settings ▸ Appearance ▸ Accent Color، منتقي لون + زر Default، يعمل في Dark و Darker و Light. يلوّن الأزرار الأساسية والتحديد والتركيز ومؤشر الوقت والمفاتيح المحددة والقيم والتايمكود، ومعاينات بطاقات الثيمات | `crates/engine/src/settings/prefs/{sections,document,queries,dialog}.rs`، `crates/ui-egui/src/theme.rs`، `crates/ui-egui/src/panels/settings.rs` | تعديل كود (`personal:`) | الإعداد `appearance.accentColor` (`#rrggbb`، فارغ = الأزرق الأصلي)، يعمل عبر الأتمتة أيضاً (`prefs.set`). اللون الفاتح جداً يُغمَّق تلقائياً حتى يبقى النص الأبيض على الأزرار مقروءاً، ونص القيم يُفتَّح/يُغمَّق حسب الثيم. الألوان تُحسب مرة عند تغيير الإعدادات، لا في كل إطار. يقابله طلب مفتوح رسمياً: storytold/effectcraft#2727. |
| 3 | **ملاحظات التطوير** (مثل لايرا): تبويب في المحدّث لكتابة المشكلات/الأفكار/التعديلات، ونسخها لشات جديد مع Claude | `personal/updater/src/changes.rs`، `notes_ui.rs` | إضافة | تُحفظ في `%LOCALAPPDATA%\Programs\EffectCraft Abdullah\change-notes.json`. لصق الملاحظات في شات = طلب تنفيذها. |
| 2 | **المحدّث والبناء التلقائي** | `personal/updater/`، `.github/workflows/personal-build.yml`، `personal/NOTES.md` | إضافة | لا يلمس كود EffectCraft. يحتاج أن يكون `abdullah` الفرع الافتراضي للفورك وأن تكون Actions مفعّلة. |
| 1 | **Ease Lab**: لوحة تنعيم مفاتيح (بديل Kease): محرّر منحنى، مكتبة منحنيات، Overshoot/Bounce، أدوات الإقحام | `personal/scriptui-panels/Ease Lab.jsx` | إضافة (لا تلمس الكود الأصلي) | يثبّتها المحدّث تلقائياً (أو File ▸ Scripts ▸ Install ScriptUI Panel…). مكتوبة من الصفر على واجهة البرمجة الموثّقة، ولا تحتوي شيئاً من كود Kease. رسمياً توجد لوحة **Ease Presets** (حفظ منحنيات وتطبيقها، بلا محرّر Overshoot/Bounce) وطلب تطويرها مفتوح (#4359)؛ العلامة تنبّه إن أضافوا Overshoot/Bounce. |

قاعدة: ما يمكن عمله كإضافة (سكربت، لوحة ScriptUI، مؤثر WebAssembly) يبقى إضافة داخل `personal/`. تعديل الكود الأصلي فقط لما لا يصلح إلا فيه، وكل تعديل في commit مستقل يبدأ عنوانه بـ `personal:`.

## آخر مزامنة

- الأصل: `storytold/effectcraft` @ `9dcb887` (2026-12-02، الإصدار 0.26.0)
