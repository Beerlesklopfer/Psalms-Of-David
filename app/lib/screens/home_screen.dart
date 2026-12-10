// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'package:material_ui/material_ui.dart';

import '../l10n/app_localizations.dart';
import '../inbox/inbox_ui.dart';
import '../models.dart';
import '../player_controller.dart';
import '../profile.dart';
import 'profile_screen.dart';
import '../widgets.dart';
import 'media_time_chart.dart';

String _greeting(AppLocalizations l) {
  final h = DateTime.now().hour;
  if (h < 11) return l.greetingMorning;
  if (h < 18) return l.greetingDay;
  return l.greetingEvening;
}

class HomeScreen extends StatelessWidget {
  const HomeScreen({super.key});

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final p = PlayerScope.of(context);
    final wide = MediaQuery.sizeOf(context).width >= 800;
    // The shortcuts are the books listened to last, whatever their kind, the latest first.
    final recent = p.recentItems();
    // New for this user, as the server decides; no row at all if there is nothing.
    final fresh = p.newBooks();

    return CustomScrollView(
      slivers: [
        SliverAppBar(
          floating: true,
          backgroundColor: Theme.of(context).colorScheme.surface,
          // The picture and the greeting open the own profile (with a server; the demo has none).
          leadingWidth: inboxBadgeShown(context) ? 56 + kInboxBadgeExtraWidth : null,
          leading: ProfileScope.maybeOf(context) == null
              ? null
              : Padding(
                  padding: const EdgeInsets.all(8),
                  child: InboxBadgeOverlay(
                    child: IconButton(
                      key: const ValueKey('home-avatar'),
                      tooltip: l.profileAvatarTooltip,
                      padding: EdgeInsets.zero,
                      onPressed: () => openProfile(context),
                      icon: const OwnAvatar(size: 36),
                    ),
                  ),
                ),
          title: Text(
            p.userName == null || p.userName!.trim().isEmpty ? _greeting(l) : l.greetingNamed(_greeting(l), p.userName!),
            style: Theme.of(context).textTheme.headlineSmall,
          ),
          actions: [RefreshButton()],
        ),
        if (p.book != null) ...[
          SliverToBoxAdapter(child: SectionHeader(l.sectionContinue)),
          SliverToBoxAdapter(child: _Resume(book: p.book!)),
        ],
        if (recent.isNotEmpty) SliverToBoxAdapter(child: SectionHeader(l.sectionRecent)),
        SliverPadding(
          padding: const EdgeInsets.symmetric(horizontal: 16),
          sliver: SliverGrid.count(
            crossAxisCount: wide ? 3 : 2,
            mainAxisSpacing: 8,
            crossAxisSpacing: 8,
            childAspectRatio: wide ? 5 : 3.2,
            children: [for (final b in recent) _Shortcut(book: b)],
          ),
        ),
        // "New" as tiles, like the library (no strip that scrolls sideways).
        if (fresh.isNotEmpty) ..._tiles(l.sectionNew, fresh, badge: l.badgeNew),
        // One row for every other member of the family: what they listened to lately.
        for (final m in p.heard)
          if (p.itemsOf(m).isNotEmpty) ..._strip(l.sectionHeardBy(m.name), p.itemsOf(m)),
        // The media time of the family as line charts: one for every member who listened lately, the own first.
        for (final m in p.family) ...[
          SliverToBoxAdapter(child: SectionHeader(m.me ? l.sectionMyMediaTime : l.sectionMediaTimeOf(m.name))),
          SliverToBoxAdapter(child: Padding(padding: const EdgeInsets.symmetric(horizontal: 16), child: MediaTimeChart(time: m))),
        ],
        const SliverToBoxAdapter(child: SizedBox(height: 32)),
      ],
    );
  }
}

/// A heading and the covers as tiles that break into lines, as in the library.
List<Widget> _tiles(String title, List<LibraryItem> books, {String? badge}) => [
      SliverToBoxAdapter(child: SectionHeader(title)),
      SliverPadding(
        padding: const EdgeInsets.symmetric(horizontal: 12),
        sliver: SliverGrid.builder(
          gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(maxCrossAxisExtent: 200, childAspectRatio: 0.74),
          itemCount: books.length,
          itemBuilder: (_, i) => ItemCard(book: books[i], badge: badge),
        ),
      ),
    ];

/// Tile with a small cover, like the quick-access shortcuts on Spotify.
class _Shortcut extends StatelessWidget {
  const _Shortcut({required this.book});

  final LibraryItem book;

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final tile = Material(
      color: cs.surfaceContainerHigh,
      borderRadius: BorderRadius.circular(6),
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: () => openItem(context, book),
        child: Row(
          children: [
            AspectRatio(aspectRatio: 1, child: Cover(book: book)),
            const SizedBox(width: 12),
            Expanded(
              child: Text(
                book.title,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                style: Theme.of(context)
                    .textTheme
                    .titleSmall
                    ?.copyWith(fontWeight: FontWeight.w600),
              ),
            ),
            const SizedBox(width: 8),
          ],
        ),
      ),
    );
    // Offline with everything shown, as the cards of the library: one that is not downloaded is dimmed and does not open.
    return (PlayerScope.maybeOf(context)?.offlineDim(book) ?? false) ? Opacity(key: ValueKey('dim-recent-${book.id}'), opacity: 0.5, child: tile) : tile;
  }
}

class _Resume extends StatelessWidget {
  const _Resume({required this.book});

  final LibraryItem book;

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final p = PlayerScope.of(context);
    final cs = Theme.of(context).colorScheme;
    final text = Theme.of(context).textTheme;
    final track = p.track!;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 16),
      child: Material(
        color: cs.surfaceContainer,
        borderRadius: BorderRadius.circular(8),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: () => openItem(context, book),
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: Row(
              children: [
                SizedBox.square(dimension: 84, child: Cover(book: book)),
                const SizedBox(width: 16),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        book.title,
                        style: text.titleMedium
                            ?.copyWith(fontWeight: FontWeight.w600),
                      ),
                      Text(
                        '${book.author} · ${l.discTrack(track.disc, track.title)}',
                        style: text.bodySmall
                            ?.copyWith(color: cs.onSurfaceVariant),
                      ),
                      const SizedBox(height: 10),
                      ClipRRect(
                        borderRadius: BorderRadius.circular(2),
                        child: LinearProgressIndicator(
                          value: p.progressOf(book),
                          minHeight: 3,
                          color: cs.primary,
                          backgroundColor: cs.outlineVariant,
                        ),
                      ),
                    ],
                  ),
                ),
                IconButton.filled(
                  tooltip: p.playing ? l.tooltipPause : l.tooltipPlay,
                  onPressed: p.toggle,
                  style: IconButton.styleFrom(
                    backgroundColor: cs.primary,
                    foregroundColor: cs.onPrimary,
                  ),
                  icon: Icon(p.playing ? Icons.pause : Icons.play_arrow),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// A heading and a row of covers that scrolls sideways.
List<Widget> _strip(String title, List<LibraryItem> books) => [
      SliverToBoxAdapter(child: SectionHeader(title)),
      SliverToBoxAdapter(
        child: SizedBox(
          height: 230,
          child: ListView.separated(
            scrollDirection: Axis.horizontal,
            padding: const EdgeInsets.symmetric(horizontal: 10),
            itemCount: books.length,
            separatorBuilder: (_, _) => const SizedBox(width: 4),
            itemBuilder: (_, i) => SizedBox(width: 156, child: ItemCard(book: books[i])),
          ),
        ),
      ),
    ];
