import assert from 'node:assert/strict';
import test from 'node:test';

import { chooseHoldemAction, holdemRules } from '../src/holdem-bot';

test('rules select Texas Hold\'em with 1/2 blinds and a 100-chip stack', () => {
  const rules = holdemRules();
  assert.equal(rules.game, 1);
  assert.equal(rules.rulesVersion, '1');
  assert.equal(rules.settings.case, 'holdEm');
  if (rules.settings.case === 'holdEm') {
    assert.equal(rules.settings.value.smallBlind, 1n);
    assert.equal(rules.settings.value.bigBlind, 2n);
    assert.equal(rules.settings.value.startingStack, 100n);
  }
});

test('checks when checking is offered, even alongside a wager', () => {
  assert.equal(chooseHoldemAction(['check', 'wager', 'fold']), 'check');
  assert.equal(chooseHoldemAction(['check']), 'check');
});

test('calls when checking is not offered', () => {
  assert.equal(chooseHoldemAction(['call', 'wager', 'fold', 'allIn']), 'call');
  assert.equal(chooseHoldemAction(['call']), 'call');
});

test('never wagers, folds, or goes all-in', () => {
  assert.equal(chooseHoldemAction(['wager', 'fold']), undefined);
  assert.equal(chooseHoldemAction(['fold', 'allIn']), undefined);
  assert.equal(chooseHoldemAction([]), undefined);
});
