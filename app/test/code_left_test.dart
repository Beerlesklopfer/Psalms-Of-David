// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'package:flutter_test/flutter_test.dart';
import 'package:psalm/screens/connect_device.dart';

void main() {
  test('the time a pairing code has left reads well for minutes, hours and days', () {
    expect(formatCodeLeft(const Duration(minutes: 14, seconds: 59)), '14:59');
    expect(formatCodeLeft(const Duration(seconds: 5)), '0:05');
    expect(formatCodeLeft(const Duration(hours: 5, minutes: 59, seconds: 59)), '5:59:59');
    expect(formatCodeLeft(const Duration(days: 13, hours: 23, minutes: 59, seconds: 30)), '13 d 23:59');
  });
}
