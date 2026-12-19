import test from 'node:test';
import assert from 'node:assert/strict';
import { selectSocialThread } from '../src/lib/social-thread-selection.ts';

const thread = [-1, 0, 1, 2, 1, 2, 3, 1].map((depth, id) => ({ depth, id }));
const ids = (options) =>
  selectSocialThread(thread, options).map(({ id }) => id);

test('limita a profundidade e permite ocultar ancestrais', () => {
  assert.deepEqual(ids({ above: false, below: 0, branching: 10 }), [1]);
  assert.deepEqual(
    ids({ above: true, below: 1, branching: 10 }),
    [0, 1, 2, 4, 7],
  );
});

test('limita cada ramo sem incluir descendentes de irmãos omitidos', () => {
  assert.deepEqual(ids({ above: false, below: 3, branching: 1 }), [1, 2, 3]);
  assert.deepEqual(
    ids({ above: false, below: 3, branching: 2 }),
    [1, 2, 3, 4, 5, 6],
  );
  assert.deepEqual(ids({ above: true, below: 3, branching: 0 }), [0, 1]);
});
