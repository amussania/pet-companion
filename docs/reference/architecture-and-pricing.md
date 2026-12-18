# Pet companion: architecture and pricing draft

Dec 16, 2026 · @Anuvrat Singh

## Summary

Rust should be the pet’s brain and the whole backend, but not every pixel. Speed users can feel comes from drawing the pet with each platform’s own tools. Apple and Google also require their own languages for the parts that make this app special: the Android overlay and the iPhone widgets.

- **One Rust core** holds the pet’s personality, behaviour, nudge rules, sync and offline storage. It runs inside the Android, iPhone and Windows apps, so the pet acts the same everywhere.
- **Thin native shells** sit around it: Kotlin on Android, Swift on iPhone. On Windows the whole app can be Rust.
- **One Rust backend** starts as a single service in AWS Mumbai. A second region is added when you launch outside India.
- **Pricing of ₹49, ₹99 and ₹149 a month works**, but store fees and GST take about 28% of every rupee on phones. Windows and web payments through UPI Autopay keep almost all of it.
- **The AI assistant** slots in later as one backend module with per-tier limits. The Rust core is shaped so it can be added without a rewrite.

Parts that depend on your feature list are marked **Placeholder**.

## Where Rust fits and where it doesn’t

Rust is a strong fit for the logic and the server, which is where most of the hard engineering lives. It is a poor fit for anything the operating system insists on owning.

| Part | Language | Why |
| --- | --- | --- |
| Pet brain (personality, moods, behaviour choices) | Rust | Written once, identical on every device, tested once |
| Sync, offline storage, nudge rules | Rust | Same reason; works without a connection |
| Backend API and workers | Rust (Axum, Tokio, Postgres) | Fast, low memory, cheap to run at Indian price points |
| Windows companion | Rust | A transparent always-on-top window is well supported in Rust |
| Android overlay and background service | Kotlin | Android’s overlay and service APIs are Kotlin and Java; Rust can’t own them |
| Android screens (sign-up, quiz, family) | Kotlin with Jetpack Compose | Native feel, smaller team risk |
| iPhone app screens | Swift with SwiftUI | Same reason |
| iPhone widgets, Lock Screen, Dynamic Island | Swift with SwiftUI | Apple only runs SwiftUI here; no other language is allowed |
| Pet animation | Rive runtime on each platform | One animation file plays everywhere; artists edit it without engineers |

**How the pieces talk.** The Rust core is compiled into each app as a native library. A tool called [UniFFI](https://ac-opensource.github.io/blog/2026-04-07-one-rust-core-across-android-and-ios.html) generates the Kotlin and Swift bindings, so the phone code calls Rust like any other function. Proton Mail ships its mobile apps on a similar shared Rust core.

**The honest costs of going Rust.**

- Build setup is fiddlier: separate native builds per phone chip type, plus an iPhone framework bundle. Budget a week or two for it at the start.
- Rust developers are fewer and pricier in India than Kotlin or Swift developers. One strong Rust engineer plus native mobile engineers is the realistic mix.
- Rust does not make the app feel snappy by itself. A smooth 60 frames a second comes from the animation runtime and native drawing. Rust’s win is a tiny, fast backend and a pet that behaves consistently.

**Considered and set aside.** Tauri 2 can build phone apps in Rust with a web view for screens, but it cannot draw over other apps or make widgets, so you would still need native code for the two features that matter most. Flutter or React Native would speed up the ordinary screens but adds a third language next to Rust.

## How the system fits together

*Diagram: One Rust core on every device, one Rust backend in Mumbai (system architecture · 3 apps, 1 backend, 3 outside services)*

Every app carries the same Rust core, so the pet behaves identically everywhere; only the shell around it changes per platform. The backend is one Rust service with separate modules, and the dashed assistant module is reserved for later.

## Where the frontend and backend live

The frontend lives on the user’s devices and is delivered through the stores. The backend lives in AWS Mumbai at launch, with a second region added for the world.

**Frontend (on devices)**

| Platform | Delivered through | Notes |
| --- | --- | --- |
| Android | Google Play | Full experience, including the overlay pet |
| iPhone | App Store | Widgets, Lock Screen, Dynamic Island version |
| Windows | Microsoft Store, plus a direct download | Full experience; non-game apps may use their own payments |
| Web (small) | Your own site | Sign-up, payments, family invites, account deletion |

**Backend, phase 1: India**

- **Region:** AWS Mumbai (ap-south-1), with nightly backups copied to AWS Hyderabad (ap-south-2) for disaster recovery. Keeping Indian users’ data in India also keeps you on the safe side of the data protection rules.
- **Shape:** one Rust service (a modular monolith), not microservices. Accounts, family, nudges, pet studio and billing are separate modules inside it. Split them only when one of them needs to scale on its own.
- **Runs on:** containers on AWS ECS Fargate behind a load balancer. Two small instances handle tens of thousands of daily users comfortably for a Rust service.
- **Data:** Postgres (AWS RDS) for accounts, pets, families and subscriptions. Redis (or its open fork Valkey) for rate limits and short-lived state. S3 for pet photos and generated art, served through CloudFront.
- **Pushes:** Firebase Cloud Messaging for Android, Apple Push Notification service for iPhone, Windows Push Notification Services or a live connection for the desktop app.
- **Slow work:** AI pet generation runs as background jobs on a queue (AWS SQS), so the app never waits on it.

**Backend, phase 2: global**

- Add a second full region when you launch abroad, most likely Frankfurt for Europe or Virginia for the Americas.
- Each account is pinned to a home region at sign-up. A small global directory only knows which region holds which account.
- Families that span countries (a mother in Delhi, a daughter in London) are the tricky case. Nudges are small messages, so the sender’s region hands them to the receiver’s region. **Placeholder:** confirm how common cross-country families are in your feature list.
- Pet art and animation files go out through the CDN everywhere, so they load fast in any country.

**Rough running cost:** a few hundred dollars a month at launch, growing mainly with AI generation and assistant usage, not with servers. Those are estimates from typical AWS pricing, to be checked once traffic is known.

## The AI assistant layer, later

The assistant is a small set of jobs the pet can do when called, not a general chatbot. Building it that way keeps it cheap enough for ₹49 to ₹149 plans and keeps the pet from sounding like a grieving family’s lost animal talking back.

**How a request flows**

1. The user wakes the pet: tap on phones, name on Windows (and later on Android, if you accept the battery cost).
2. The phone turns speech into text on the device, using Android’s and Apple’s built-in speech recognition. Audio never leaves the phone, which helps privacy and cost.
3. The text goes to an **assistant module** in the Rust backend.
4. That module first tries cheap rules for common asks (“remind me at 6”, “tell Mum I drank water”). Only what rules can’t handle goes to a language model.
5. The language model can only call a short list of tools you define: set a reminder, send a nudge, start a timer, read the day’s nudges. **Placeholder:** the real tool list comes from your feature list.
6. The pet replies with an animation plus a short line of text or a sound, then goes back to roaming.

**Guardrails built in from day one**

- **Model provider behind one interface**, so you can switch providers or use a cheaper model for India without touching the apps.
- **Monthly quota per tier**, counted in the backend. When it runs out the pet still works; only the assistant pauses.
- **The pet never claims to be the real animal** and never speaks as if from beyond. A memorial pet that says “I miss you” is the fastest way to hurt users and earn bad press.
- **Logs keep text only, briefly,** and users can delete them.

**What to prepare now:** keep a slot for the assistant in the Rust core’s event system and in the backend, but build none of it in the first version. Then it ships as an update, not a rewrite.

## One pet on every device

The pet can follow the person across phone, laptop, tablet, TV and watch, but only phones and computers let it roam freely. Everywhere else it lives in a home spot: a widget, a TV room or a watch face.

| Device | What the pet can do | Verdict | When |
| --- | --- | --- | --- |
| Android phone | Roams over other apps | Doable now | First version |
| Windows PC | Roams the desktop, wakes to its name | Doable now | First version |
| iPhone | Widgets, Lock Screen, Dynamic Island, in-app | Workaround | First version |
| Mac | Roams the desktop like Windows; desktop pets are common on the Mac App Store | Doable now | Soon after launch; reuses the Rust Windows app |
| iPad | Same as iPhone: widgets and in-app, no roaming | Workaround | Soon after launch; reuses the iPhone app |
| Android TV and Google TV | Full-screen “pet’s room” app, and a screensaver where the TV maker allows it. Cannot roam over shows: the overlay setting is missing on many TVs, and picture-in-picture on TV only allows communication, smart home, health and ticker apps | Hard to roam; app works | Later |
| Apple TV | In-app room and the Top Shelf row only; no overlays | Hard to roam; app works | Later |
| Wear OS and Apple Watch | A pet glance on a tile, complication or Smart Stack, tap to pet, family nudges on the wrist | Workaround | Later |

**How one pet moves between devices.** The pet is in one place at a time, the way a real pet is.

- Each signed-in device reports to the backend when the person is actively using it. A small **presence** module keeps track of the most recently active device.
- When the person moves to another device, the pet walks off the edge of the old screen and trots onto the new one a moment later. Devices left behind show the pet asleep in its home spot.
- Family nudges and pet reminders go to the active device only, so the person isn’t buzzed on three screens at once.
- The Rust core syncs mood, hunger, memories and days together through the backend, so the pet is the same pet everywhere. Offline devices catch up when they reconnect.
- Presence uses a live connection on desktops and TVs, and push notifications on phones, so it doesn’t drain phone batteries.

**Cost of each extra device.** Every new device type adds a native shell and its own store review. Mac and iPad are cheap because they reuse existing code. TVs and watches are new shells with small screens or remote controls, so they come after launch.

## Pricing and payments for India

A free tier plus three paid plans at ₹49, ₹99 and ₹149 a month is workable. The catch is that phone purchases lose about 28% to GST and store fees, so the cheapest plan has to stay cheap to serve.

**Every paid plan is a monthly subscription that renews automatically. None of them is a one-time fee.** The yearly prices are the same subscription, paid 12 months at a time. Recurring income is what pays for AI, which costs money every time someone uses it, so a one-time fee would lose money on active users.

**Tiers from feature list draft 1, not yet reviewed by AV**

| Plan | Price | What it unlocks |
| --- | --- | --- |
| Free | ₹0 | 7-day preview of the full pet; pausing or resting a pet and grief support stay free forever |
| Companion | ₹49 a month | One pet on phone and laptop: first meeting, quirk quiz, coat painted from a photo (first painting only), name response (tap on phones, voice on Windows), feeding, petting, sleep, fetch, surprises, memory jar, bond levels, festivals |
| Family | ₹99 a month | Up to 5 family members, family nudges and circle, repainting the art, pet visits, uploading real sounds, tricks, shared memory wall, care log for a living pet |
| Forever and Smart | ₹149 a month | Multiple pets, keepsake book, anniversary care, the name-triggered assistant, opt-in AI notes inspired by the pet |

Full list: [feature list draft 1](https://claude.ai/artifact/N8t5q65RJEBtxuPQbz4X1L). Annual prices are still to be set; about four months free (₹399, ₹799, ₹1,199) is a sensible starting point.

One rule worth keeping no matter what the tiers become: **if someone stops paying, their pet goes to rest, which is always free. It is never deleted or “lost”.** Charging grieving people to keep a pet alive would damage trust in the brand.

**How each platform takes payment**

| Platform | Payment method | Fee | You keep from ₹49 |
| --- | --- | --- | --- |
| Windows and web | Razorpay with UPI Autopay, cards, netbanking | About 2% gateway fee | About ₹40 |
| Android | Google Play Billing | 15% on subscriptions | About ₹35 |
| iPhone | Apple in-app purchase | 15% with Apple’s Small Business Program, otherwise 30% in year one | About ₹35 |

All prices include 18% GST, which is about ₹7.50 of every ₹49. On ₹99 you keep about ₹71 through the stores and ₹82 direct. On ₹149 it is about ₹107 and ₹123.

**Decisions inside this**

- **Join Apple’s Small Business Program** before launch. It halves Apple’s cut until you earn $1 million a year.
- **Skip Google’s alternative billing at first.** It lets Android users pay by UPI inside the app, but Google still takes 11%, so on ₹49 you gain well under ₹1 for real extra work. Revisit at scale.
- **Use UPI Autopay for direct payments.** It is the habit Indian users already have for small subscriptions. The bank sends a reminder before each charge, which suits a gentle brand.
- **One subscription record for every platform.** The Rust backend listens to Google, Apple and Razorpay and keeps one record per account. Pay on Windows, and your phone unlocks too.
- **Price for other countries per store.** Both stores let you set a separate price per country. Outside India, web payments can move to Stripe.

**What the cheapest plan can afford.** About ₹35 a month per Basic user has to cover servers, pushes and the user’s share of AI. Servers and pushes cost paise per user. Generating a pet’s art is the real cost, so cap redo attempts on Free and Basic, and keep the assistant off the ₹49 plan.

**How the monthly price covers AI costs**

AI is cheap per use, but not free, so each plan gets a monthly allowance that fits its margin. Figures below are rough estimates at about ₹88 to the dollar, using the worst case (a purchase through the app stores).

| Plan | You keep per month | Servers and pushes (estimate) | AI included | AI cost per user (estimate) | Left over |
| --- | --- | --- | --- | --- | --- |
| Companion ₹49 | about ₹35 | ₹3 to ₹5 | First pet painting only, a one-time cost spread over the months | under ₹5 | about ₹25 |
| Family ₹99 | about ₹71 | ₹3 to ₹5 | Repainting the art, within a monthly cap | ₹10 to ₹20 | about ₹45 |
| Forever and Smart ₹149 | about ₹107 | ₹3 to ₹5 | Assistant: about 300 requests a month on a small model, plus AI notes | under ₹10 | about ₹90 |

**Why the assistant is affordable at ₹149.** A short assistant request (the pet’s instructions plus a sentence from the user, and a one-line reply) runs to about 1,500 tokens in and 150 out. On a small, fast model such as Claude Haiku 5.5, priced at $0.10 per million tokens in and $0.50 per million out, that is about ₹0.02 a request. So 300 requests cost roughly ₹6. On a mid-sized model such as Claude Sonnet 5.5 ($2 in, $10 out per million), the same request costs about ₹0.40, and 300 requests would cost about ₹120, more than the whole plan earns. **Default to a small model, and keep the bigger one for the rare request that needs it.**

**Guardrails that keep the margin safe**

- The backend counts each user’s AI use against their plan’s monthly allowance. When it runs out, the pet keeps working and only the AI features pause until next month.
- Speech becomes text on the phone itself, so voice costs you nothing on the server.
- Common requests (“remind me at 6”) are handled by simple rules before any AI is called.
- A top-up pack (for example ₹29 for 200 more assistant requests) can serve heavy users without raising everyone’s price. **Placeholder:** decide whether to offer this.
- Recheck these numbers once real usage is known. AI prices change often and tend to fall, which only widens the margin.

## Privacy and India’s data protection rules

India’s data protection law (the DPDP Act, with rules notified in November 2025) phases in its main duties by about mid-2027, which is right around your launch. Building for it now is cheaper than retrofitting.

- **Children need verified parental consent.** The rules require it for anyone under 18. Your mother-and-daughter example makes teenagers a likely user group, so sign-up needs an age check and a parent consent flow. **Placeholder:** decide whether under-18s are in scope at launch.
- **Clear consent, easy withdrawal.** Plain-language notice of what you collect and why, with a visible way to withdraw consent and delete the account.
- **Breaches must be reported fast:** to affected users straight away and to the Data Protection Board, with a full report within 72 hours.
- **Data stays in India by default.** Transfers abroad are allowed for now, but the government can restrict some kinds of data. Mumbai hosting avoids the question.
- **Voice stays on the device.** Speech is turned into text on the phone, and only text reaches the server.
- **Family links are two-way consent.** Both people agree before anyone can nudge anyone, and either can leave at any time.

An Indian privacy lawyer should review this before launch. This section is a map, not legal advice.

## Build order, team, and what’s waiting on your feature list

The first version takes about five to six months with six people. Rust adds a little time at the start and saves time afterwards, because the pet’s logic is written once.

**Build order**

1. **Weeks 1 to 3:** Rust core skeleton with bindings to Android, iPhone and Windows; backend skeleton in Mumbai; the art style and first animated body template.
2. **Weeks 4 to 10:** Android app with the roaming pet, sign-up, quiz, pet studio, family linking and nudges.
3. **Weeks 11 to 16:** Windows companion, iPhone app with widgets and Dynamic Island, payments on all three platforms.
4. **Weeks 17 to 22:** closed beta with real families and pet owners in India, fixes, store reviews, launch.
5. **After launch:** the AI assistant module, voice wake on Android if users want it, then the second region for global launch.

**Team**

| Role | Load | Main work |
| --- | --- | --- |
| Rust engineer (lead) | Full time | Shared core, backend, billing records |
| Android engineer | Full time | Kotlin shell, overlay, background service |
| iPhone engineer | Full time from week 8 | Swift shell, widgets, Live Activities |
| Backend and DevOps engineer | Full time | AWS setup, queues, pushes, payments |
| Animator and illustrator | Full time | Rive body templates and behaviours |
| Product designer | Half time | Onboarding, quiz, permission screens |

The earlier rough budget of ₹40 to 60 lakh for a lean Indian team still holds. Senior Rust engineers in India cost more than average, so plan toward the top of that range.

**Waiting on your feature list**

- [ ] Final tier contents and which features sit on which plan
- [ ] The assistant’s first jobs (reminders, timers, messages to family, others)
- [ ] Whether under-18 users are allowed at launch
- [ ] How many pets and family members each plan allows
- [ ] Which countries come right after India
- [ ] Any feature that needs live data from the internet (weather, calendar, health apps)

## Sources

- [Google Play: billing requirements for developers serving users in India](https://support.google.com/googleplay/android-developer/answer/13306652?hl=en)
- [Google Play and Apple subscription fees in 2026](https://pricepush.app/blog/google-play-subscription-fees-2026-real-math)
- [Apple’s 2022 App Store pricing overhaul, including INR price points](https://business-standard.com/article/technology/apple-overhauls-store-pricing-to-offer-flexibility-for-app-developers-122120701208_1.html)
- [UPI Autopay charges and economics](https://www.zoho.com/payments/academy/payment-processing/upi-autopay-charges-limits-and-economics.html)
- [Razorpay UPI Autopay](https://razorpay.com/upi-autopay)
- [One Rust core across Android and iOS with UniFFI](https://ac-opensource.github.io/blog/2026-04-07-one-rust-core-across-android-and-ios.html)
- [Proton Mail’s next-generation mobile apps](https://proton.me/uk/blog/next-generation-proton-mail-mobile-apps)
- [Android foreground service types](https://developer.android.com/develop/background-work/services/fgs/service-types)
- [DPDP Rules 2025 summary, India Briefing](https://www.india-briefing.com/news/dpdp-rules-2025-india-data-protection-law-compliance-40769.html)
- [Earlier feasibility map for this app](https://claude.ai/artifact/1vCML3TmMWi8FRZ1LntZZJ)
