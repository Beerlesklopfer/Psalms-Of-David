// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
// What the About page says about who makes the app and whom to tell about a security problem,
// as the EU Cyber Resilience Act (CRA) asks of a product with digital elements. One place, so
// that the facts are changed here and nowhere else.

/// The version of the app. The Flutter tool passes the build name (`--build-name`, else `version:`
/// in pubspec.yaml) to every build as the define FLUTTER_BUILD_NAME, so it is never typed here.
const appVersion = String.fromEnvironment('FLUTTER_BUILD_NAME', defaultValue: 'dev');

/// Who makes the app.
const manufacturerName = 'Jörg Bernau';

/// The website of the product (privacy policy, support, downloads) and the email address of the manufacturer (the contact for everything but security reports).
const manufacturerWebsite = 'https://psalms.bernau.family/';
const manufacturerEmail = 'Joerg@bernau.family';

/// Where to report a vulnerability (also the single point of contact for users).
const securityContact = 'Joerg@bernau.family';

/// Until when security updates are given. `null` while the owner has not decided: the page then
/// says so openly and does not invent a date. Set it as `'2029-12-31'`.
const String? supportUntil = null;

/// Where the source code is: the AGPL asks that everyone who uses the program can get it.
const sourceUrl = 'https://github.com/Beerlesklopfer/Psalms-Of-David';

/// The licence of the app.
const licenseName = 'AGPL-3.0-or-later';
