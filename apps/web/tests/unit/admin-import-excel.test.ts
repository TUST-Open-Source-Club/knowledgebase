import { describe, expect, it } from 'vitest';
import * as XLSX from 'xlsx';

import { fillImportTemporaryPasswords } from '../../shared/admin-import-excel';

function roundTripSheet(sheet: XLSX.WorkSheet): XLSX.WorkSheet {
  const workbook = XLSX.utils.book_new();
  XLSX.utils.book_append_sheet(workbook, sheet, 'Users');
  const bytes = XLSX.write(workbook, { type: 'array', bookType: 'xlsx' });
  const reloaded = XLSX.read(bytes, { type: 'array' });
  const name = reloaded.SheetNames[0];
  if (!name || !reloaded.Sheets[name]) {
    throw new Error('重新读取工作表失败');
  }
  return reloaded.Sheets[name];
}

describe('fillImportTemporaryPasswords', () => {
  it('expands !ref to column C for two-column sheets so exported xlsx retains passwords', () => {
    const sheet = XLSX.utils.aoa_to_sheet([
      ['email', 'name'],
      ['alice@example.com', 'Alice'],
      ['bob@example.com', 'Bob'],
    ]);
    expect(sheet['!ref']).toBe('A1:B3');

    fillImportTemporaryPasswords(sheet, [
      { email: 'alice@example.com', password: 'Kb1111!aaaa' },
      { email: 'bob@example.com', password: 'Kb2222!bbbb' },
    ]);

    expect(sheet['!ref']).toBe('A1:C3');
    const reloaded = roundTripSheet(sheet);
    expect(reloaded.C2?.v).toBe('Kb1111!aaaa');
    expect(reloaded.C3?.v).toBe('Kb2222!bbbb');
  });

  it('recognizes E-mail header and skips overwriting the header row', () => {
    const sheet = XLSX.utils.aoa_to_sheet([
      ['E-mail', 'Name', 'Note', 'Password'],
      ['first@example.com', 'First', 'team', ''],
    ]);

    fillImportTemporaryPasswords(sheet, [{ email: 'FIRST@example.com', password: 'Kb3333!cccc' }]);

    expect(sheet.D1?.v).toBe('Password');
    expect(sheet.D2?.v).toBe('Kb3333!cccc');
  });

  it('does not treat a first data row as header when column B contains 邮箱', () => {
    const sheet = XLSX.utils.aoa_to_sheet([
      ['alice@example.com', '邮箱'],
      ['bob@example.com', 'Bob'],
    ]);

    fillImportTemporaryPasswords(sheet, [
      { email: 'alice@example.com', password: 'Kb4444!dddd' },
      { email: 'bob@example.com', password: 'Kb5555!eeee' },
    ]);

    expect(sheet['!ref']).toBe('A1:C2');
    expect(sheet.C1?.v).toBe('Kb4444!dddd');
    expect(sheet.C2?.v).toBe('Kb5555!eeee');
  });

  it('preserves non-A1 origin offset and expands !ref accurately', () => {
    const sheet: XLSX.WorkSheet = {
      '!ref': 'A2:B4',
      A2: { t: 's', v: 'E-mail' },
      B2: { t: 's', v: 'Name' },
      A3: { t: 's', v: 'alice@example.com' },
      B3: { t: 's', v: 'Alice' },
      A4: { t: 's', v: 'bob@example.com' },
      B4: { t: 's', v: 'Bob' },
    };

    fillImportTemporaryPasswords(sheet, [
      { email: 'alice@example.com', password: 'Kb6666!ffff' },
      { email: 'bob@example.com', password: 'Kb7777!gggg' },
    ]);

    expect(sheet['!ref']).toBe('A2:C4');
    expect(sheet.C2).toBeUndefined();
    expect(sheet.C3?.v).toBe('Kb6666!ffff');
    expect(sheet.C4?.v).toBe('Kb7777!gggg');

    const reloaded = roundTripSheet(sheet);
    expect(reloaded.C3?.v).toBe('Kb6666!ffff');
    expect(reloaded.C4?.v).toBe('Kb7777!gggg');
  });
});
