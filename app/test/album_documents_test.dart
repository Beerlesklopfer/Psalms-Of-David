// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:psalm/ebooks/ebook.dart';
import 'package:psalm/l10n/app_localizations.dart';
import 'package:psalm/models.dart';
import 'package:psalm/offline/library_cache.dart';
import 'package:psalm/player_controller.dart';
import 'package:psalm/screens/item_screen.dart';

LibraryItem _album({List<Ebook> documents = const []}) => LibraryItem(
  id: '7',
  title: 'Ultimate Christmas',
  author: 'Alfred',
  color: const Color(0xFF6E1F2B),
  kind: 'music',
  tracks: const [Track(disc: 1, number: 1, title: 'Jingle Bells', length: Duration(minutes: 2))],
  documents: documents,
);

Widget _app(LibraryItem book) => PlayerScope(
  controller: PlayerController([book]),
  child: MaterialApp(
    locale: const Locale('de'),
    localizationsDelegates: AppLocalizations.localizationsDelegates,
    supportedLocales: AppLocalizations.supportedLocales,
    home: ItemScreen(book: book),
  ),
);

void main() {
  final piano = Ebook.fromJson({'id': 3, 'format': 'pdf', 'title': 'Jingle Bells - Piano', 'author': '', 'size_bytes': 10, 'mtime_ms': 5, 'book_id': 7})!;

  testWidgets('the album page lists the documents of the album under their own heading', (tester) async {
    await tester.pumpWidget(_app(_album(documents: [piano])));
    await tester.scrollUntilVisible(find.byKey(const ValueKey('document-3')), 200);
    expect(find.text('Begleitmaterial'), findsOneWidget);
    expect(find.text('Jingle Bells - Piano'), findsOneWidget);
    expect(find.byIcon(Icons.picture_as_pdf_outlined), findsOneWidget);
  });

  testWidgets('an album without documents has no such heading', (tester) async {
    await tester.pumpWidget(_app(_album()));
    expect(find.text('Begleitmaterial'), findsNothing);
  });

  test('the documents are kept with the album for the offline library', () {
    final back = itemFromJson(itemToJson(_album(documents: [piano])));
    expect(back.documents.single.id, 3);
    expect(back.documents.single.isPdf, isTrue);
    expect(back.documents.single.title, 'Jingle Bells - Piano');
  });
}
