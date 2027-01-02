"""Which button of the game each damaging or healing effect belongs to: the table of the combat meter (F9).

  python tools/effects/effect_names.py DATA NAMES OUT [UPON]
      DATA: folder with the game's own mods/*/gamedata XML (read from the installation); NAMES: the client's catalog of buttons and talents

Nothing is told by the names of the effects: from every ability, trait and talent of a hero the data's own references are followed (effect to effect,
behavior, missile, unit that is made, its weapon) and the nearest one that leads to an effect gives it its button.
OUT: lines "effect<TAB>hero<TAB>button": `*` for the hero's own weapon, hero empty for what belongs to everybody.
UPON: lines "name<TAB>hero<TAB>button<TAB>deals" for the reasons of a hit: the effects upon units (behaviors) and the conditions (validators, by the
behavior or talent they ask for). deals is 1 where a behavior, or a talent's change of it, has a field of the damage its bearer deals."""
import sys, re, json, collections, pathlib
import xml.etree.ElementTree as ET

# what every hero has on his card and is no ability of his
COMMON = {'Hearthstone', 'HearthstoneNoMana', 'AmazonWarTravelerSummonMount', 'Mount', 'Dismount', 'CaptureMacGuffin', 'CaptureMacGuffinTwo', 'LootSpray', 'LootYellVoiceLine', 'LootTaunt', 'LootDance', 'Taunt', 'Dance'}
WORDS = r'[A-Z]+(?![a-z])|[A-Z]?[a-z]+|[0-9]+'
KINDS = {'Effect', 'Behavior', 'Abil', 'Weapon', 'Unit', 'Talent', 'Hero', 'Button', 'Accumulator', 'Turret', 'Item', 'Validator'}
def kind_of(tag):
    for k in sorted(KINDS, key=len, reverse=True):
        if tag.startswith('C' + k): return k
# which catalogs a field may name, by the field's own word; everything else is looked for among the effects and behaviors
def kinds_for(field, owner):
    f = field.lower()
    if 'validator' in f or f in ('requirements', 'editorcategories', 'name', 'id', 'parent', 'model', 'sound', 'alert', 'kind', 'damagekind', 'marker', 'categories', 'impactlocation', 'launchlocation', 'whichunit'): return ()
    if 'remove' in f or 'cancel' in f or 'require' in f or 'exclude' in f: return ()
    if 'weapon' in f: return ('Weapon',)
    if 'turret' in f: return ('Turret',)
    if 'unit' in f: return ('Unit',)
    if 'abil' in f: return ('Abil',)
    if 'behavior' in f or 'buff' in f: return ('Behavior',)
    if 'effect' in f: return ('Effect',)
    return ('Effect', 'Behavior')

def main(data, names, out, upon=None):
    catalog = json.load(open(names, encoding='utf-8'))
    named_in_game = {k.lower(): v['name'] for part in ('talents', 'buttons') for k, v in catalog[part].items() if re.search('[А-Яа-я]', v['name'] or '')}
    has_name = lambda button: button == '*' or button.lower() in named_in_game
    entries = {k: {} for k in KINDS}
    for path in sorted(pathlib.Path(data).rglob('*.xml')):
        try: root = ET.parse(path).getroot()
        except ET.ParseError as e: print('not read:', path.name, e); continue
        for e in root:
            k = kind_of(e.tag)
            if k and e.get('id'): entries[k].setdefault(e.get('id'), []).append(e)
    print({k: len(v) for k, v in entries.items()})
    # a field of an entry as (its name, the value, the element); the class's defaults are left out, parents are followed
    memo = {}
    def fields(kind, name, seen=()):
        key = (kind, name)
        if key in memo: return memo[key]
        got = []
        for e in entries[kind].get(name, ()):
            parent = e.get('parent')
            if parent and parent not in seen and parent != name: got += fields(kind, parent, seen + (name,))
            for x in e.iter():
                if x is e: continue
                if x.get('value'): got.append((x.tag, x.get('value').replace('##id##', name), x))
                for a, v in x.attrib.items():
                    if a not in ('value', 'index', 'removed'): got.append((a if a != 'Link' else x.tag, v.replace('##id##', name), x))
        memo[key] = got
        return got
    def leads(kind, name):
        all = []
        fs = fields(kind, name)
        if kind in ('Abil', 'Effect', 'Behavior', 'Weapon', 'Turret', 'Accumulator'):
            for f, v, x in fs:
                for k in kinds_for(f, kind):
                    if k == 'Abil' and kind != 'Abil': continue   # an order to another ability, its cooldown: not what it does itself
                    if v in entries[k] and (k, v) != (kind, name): all.append((k, v))
        elif kind == 'Unit':
            for f, v, x in fs:
                if x.tag in ('WeaponArray', 'BehaviorArray') and f in ('WeaponArray', 'BehaviorArray'):
                    k = x.tag[:-5]
                    if v in entries[k]: all.append((k, v))
                if x.tag == 'AbilArray' and f == 'AbilArray' and v in entries['Abil']: all.append(('Abil', v))
        return all
    def walk(starts, most=14):
        far = {s: 0 for s in starts}
        todo = collections.deque(starts)
        while todo:
            at = todo.popleft()
            if far[at] >= most: continue
            for to in leads(*at):
                if to not in far: far[to] = far[at] + 1; todo.append(to)
        return far
    def damages(name):
        return any(e.tag in ('CEffectDamage', 'CEffectCreateHealer', 'CEffectModifyUnit', 'CEffectLaunchMissile', 'CEffectApplyBehavior', 'CEffectSet') for e in entries['Effect'][name])
    table, on_units = {}, {}
    # what everybody has: the way home and the mounts; what they lead to is no hero's own
    everybody = {k: walk([('Abil', a) for a in entries['Abil'] if k in a]) for k in ('Hearthstone', 'Mount')}
    common = {e for far in everybody.values() for k, e in far if k == 'Effect'}
    talents_all = {}
    for hero in entries['Hero']:
        buttons = []      # (button, rank, starts)
        unit = None
        trees = []
        for e in entries['Hero'][hero]:
            u = e.find('Unit')
            if u is not None and u.get('value'): unit = u.get('value')
            for a in e.findall('HeroAbilArray'):
                button = a.get('Button') or a.get('Abil')
                if not button: continue
                starts = [('Abil', a.get('Abil'))] if a.get('Abil') in entries['Abil'] else []
                buttons.append((button, 0, starts))
            trees += [t.get('Talent') for t in e.findall('TalentTreeArray') if t.get('Talent')]
        if not trees and not buttons: continue
        unit = unit or 'Hero' + hero
        units = [unit] + [u for u in entries['Unit'] if u.startswith(unit) and u != unit]
        for e in entries['Hero'][hero]:
            for a in e.findall('AlternateUnitArray') + e.findall('VariationUnitArray'):
                if a.get('value'): units.append(a.get('value'))
        named = {b.lower() for b, _, _ in buttons}
        # what the unit's card offers besides: the second presses, the forms
        own_abils, own_behaviors, weapons = [], [], []
        for u in units:
            for f, v, x in fields('Unit', u):
                if x.tag == 'AbilArray' and v in entries['Abil']: own_abils.append(v)
                if x.tag == 'BehaviorArray' and v in entries['Behavior']: own_behaviors.append(v)
                if x.tag == 'WeaponArray' and v in entries['Weapon']: weapons.append(v)
            for e in entries['Unit'].get(u, ()):
                for l in e.iter('LayoutButtons'):
                    face = l.get('Face') or (l.find('Face').get('value') if l.find('Face') is not None else None)
                    cmd = l.get('AbilCmd') or (l.find('AbilCmd').get('value') if l.find('AbilCmd') is not None else None)
                    if face and cmd and cmd.split(',')[0] in entries['Abil']: buttons.append((face, 1, [('Abil', cmd.split(',')[0])]))
        best, best_upon = {}, {}
        def offer(kind, effect, far, rank, button):
            if kind == 'Behavior' and has_name(button) and button not in COMMON:
                old = best_upon.get(effect)
                if old is None or (rank, far) < old[0]: best_upon[effect] = ((rank, far), button)
            if kind != 'Effect': return
            if not has_name(button) or button in COMMON or 'Mount' in button and rank > 0: return
            if effect in common and not effect.startswith(hero): return
            old = best.get(effect)
            if old is None or (rank, far) < old[0]: best[effect] = ((rank, far), button)
        for button, rank, starts in buttons:
            for (k, name), far in walk(starts).items():
                offer(k, name, far, rank, button)
        for w in weapons:
            for (k, name), far in walk([('Weapon', w)]).items():
                offer(k, name, far, 0, '*')
        # a trait without an ability: its button names a behavior of the unit, or the other way round
        traits = [b for b, _, s in buttons if not s]
        for b in own_behaviors:
            button = next((t for t in traits if t == b or b.startswith(t)), None) or next((b2 for b2, _, _ in buttons if b.startswith(b2)), None) or (b if b in entries['Button'] else None) or (traits[0] if len(traits) == 1 and b.startswith(hero) else None)
            if not button: continue
            for (k, name), far in walk([('Behavior', b)]).items():
                offer(k, name, far, 2, button)
        for a in own_abils:
            button = a if a in entries['Button'] else None
            if button:
                for (k, name), far in walk([('Abil', a)]).items():
                    offer(k, name, far, 3, button)
        for t in trees:
            starts, face = [], t
            for e in entries['Talent'].get(t, ()):
                if e.find('Face') is not None: face = e.find('Face').get('value')
                for x in e.iter():
                    if x.tag in ('Abil', 'Behavior') and x.get('value') in entries[x.tag]: starts.append((x.tag, x.get('value')))
                    if x.tag == 'Modifications':
                        get = lambda n: x.get(n) or (x.find(n).get('value') if x.find(n) is not None else None)
                        cat, field, value = get('Catalog'), get('Field') or '', get('Value')
                        if value and (cat in KINDS or cat in ('Effect', 'Behavior', 'Unit', 'Abil', 'Weapon')):
                            for k in kinds_for(re.split(r'[\[.]', field)[0], cat):
                                if value in entries[k]: starts.append((k, value))
            talents_all[t] = face
            for (k, name), far in walk(starts).items():
                offer(k, name, far, 4, face)
            # what the talent alone turns on, by the validators of the effect (PlayerHasTalent)
        for effect, (_, button) in best.items():
            if damages(effect): table[(effect, hero)] = button
        for name, (_, button) in best_upon.items(): on_units[(name, hero)] = button
    # an effect that asks for a talent before it does anything is the talent's
    asks = {}
    for v, es in entries['Validator'].items():
        for e in es:
            if e.tag == 'CValidatorPlayerTalent' or 'Talent' in e.tag:
                t = next((x.get('value') for x in e.iter() if x.tag in ('Value', 'Talent') and x.get('value') in talents_all), None)
                find = e.find('Find')
                if t and not (find is not None and find.get('value') == '0'): asks[v] = t
    gated = 0
    for (effect, hero), button in list(table.items()):
        es = entries['Effect'][effect]
        if not any(e.tag in ('CEffectDamage', 'CEffectCreateHealer') for e in es): continue
        ts = {asks[x.get('value')] for e in es for x in e.findall('ValidatorArray') if x.get('value') in asks}
        if len(ts) == 1: table[(effect, hero)] = talents_all[ts.pop()]; gated += 1
    # the heroes' other weapons (a form, a mode), and what everybody has on his card: after all that is a hero's own
    some = lambda e: any(x.tag in ('CEffectDamage', 'CEffectCreateHealer', 'CEffectModifyUnit') for x in entries['Effect'][e])
    known = {e for e, _ in table}
    for (k, e), far in walk([('Weapon', w) for w in entries['Weapon']]).items():
        if k == 'Effect' and e not in known and some(e) and 'Weapon' in e or k == 'Effect' and e not in known and some(e) and far < 3: table[(e, '')] = '*'
    for k, e in everybody['Hearthstone']:
        if k == 'Effect' and some(e) and e not in {x[0] for x in table}: table[(e, '')] = 'Hearthstone'
    # The data call an effect after its button. That decides where no reference leads to the effect (it is made by a script or by the program
    # itself), and where one leads there from another button or from the weapon only (a trait that waits for a blow, a talent of another ability).
    heroes = sorted({x[1] for x in table if x[1]}, key=len, reverse=True)
    by_effect = collections.defaultdict(list)
    for e, h in table: by_effect[e].append(h)
    buttons_of_heroes = {b: set(re.findall(WORDS, b)) for b in set(table.values()) | set(talents_all.values()) | {a.get('Button') for h in entries['Hero'] for x in entries['Hero'][h] for a in x.findall('HeroAbilArray') if a.get('Button')} if b != '*' and has_name(b) and b not in COMMON}
    after = other = 0
    for e in entries['Effect']:
        if not some(e): continue
        words = re.findall(WORDS, e)
        hero = next((h for h in heroes if e.startswith(h)), None)
        own = None
        for n in range(len(words), 1 if hero else 2, -1):
            stem = ''.join(words[:n])
            if hero and len(stem) <= len(hero): break
            own = next((b for b in (stem, stem + 'Talent') if has_name(b) and b not in COMMON and b in buttons_of_heroes), None)
            if own: break
        had = by_effect.get(e)
        if had:
            if own:
                for h in had:
                    b = table[(e, h)]
                    if (not h or h == hero or not hero) and b != own and (b == '*' or not e.startswith(b[:-6] if b.endswith('Talent') else b)) and not (b == '*' and 'Weapon' in e and 'Weapon' not in own and not own.endswith('Talent')): table[(e, h)] = own; other += 1
            if had != [''] or table[(e, '')] != '*' or own: continue
        if own: table[(e, hero or '')] = own; after += 1; continue
        # the same words with one more among them: CloudSerpentWeapon.. and LiLiCloudSerpent, JainaWaterElemental.. and JainaSummonWaterElemental
        words = [w for w in words if w not in ('Weapon', 'Damage', 'Create', 'Healer', 'Heal', 'Modify', 'Unit', 'Splash')]
        for n in range(len(words), 1, -1):
            part = set(words[:n])
            found = sorted((b for b in buttons_of_heroes if part <= buttons_of_heroes[b] and len(part - set(re.findall(WORDS, hero or ''))) > 1), key=lambda b: (len(b), b))
            if found:
                if had: del table[(e, '')]
                table[(e, hero or '')] = found[0]; after += 1; break
    print(other, 'by their own name against the references')
    print(after, 'by their own name')
    lines = [f'{e}\t{h}\t{b}' for (e, h), b in sorted(table.items()) if any(x.tag in ('CEffectDamage', 'CEffectCreateHealer', 'CEffectModifyUnit') for x in entries['Effect'][e])]
    pathlib.Path(out).write_text('\n'.join(lines) + '\n', encoding='utf-8', newline='\n')
    print(len(lines), 'lines,', len({l.split('\t')[1] for l in lines}), 'heroes,', gated, 'by a talent, ', len({l.split('\t')[2] for l in lines}), 'buttons')
    if upon: write_upon(upon, entries, fields, on_units, talents_all, has_name, buttons_of_heroes, heroes, catalog)
def write_upon(out, entries, fields, on_units, talents_all, has_name, buttons_of_heroes, heroes, catalog):
    icons = collections.defaultdict(list)
    for part in ('buttons', 'talents'):
        for k, v in catalog[part].items():
            if v.get('iconSource') and has_name(k): icons[v['iconSource'].replace('\\', '/').lower()].append(k)
    of_hero = lambda b: next((h for h in heroes if b.startswith(h)), None)
    traits = {a.get('Button') for es in entries['Hero'].values() for e in es for a in e.findall('HeroAbilArray') if a.find("Flags[@index='Trait']") is not None}
    # what the behavior shows of itself: its face, its icon if a button of the same hero has it
    def shown(b):
        hero = of_hero(b)
        for f, v, x in reversed(fields('Behavior', b)):
            if x.tag == 'Face':
                words = re.findall(WORDS, v)
                for n in range(len(words), 1, -1):
                    stem = ''.join(words[:n])
                    own = next((c for c in (stem, stem + 'Talent') if has_name(c) and c not in COMMON), None)
                    if own: return own
        for f, v, x in reversed(fields('Behavior', b)):
            if x.tag == 'InfoIcon' and hero:
                same = sorted((c for c in icons.get(v.replace('\\', '/').lower(), ()) if of_hero(c) == hero), key=lambda c: (c not in traits, len(c), c))
                if same: return same[0]
    # the same words as a button of its hero begins with, or that are all among them (as with the effects above)
    def by_words(b):
        hero, words = of_hero(b), re.findall(WORDS, b)
        for n in range(len(words), 1, -1):
            stem = ''.join(words[:n])
            if hero and len(stem) <= len(hero): break
            own = next((c for c in (stem, stem + 'Talent') if has_name(c) and c not in COMMON and c in buttons_of_heroes), None)
            if own: return own
        if not hero:
            # a name without its hero: where all its words, but those of the trade, are in the buttons of one hero only
            own = {w for w in words if w not in ('Buff', 'Debuff', 'Behavior', 'Armor', 'Carry', 'Damage', 'Increase', 'Decrease', 'Controller', 'Talent', 'Quest', 'Token', 'Accumulator', 'Heroes', 'Hit', 'Stack', 'Stacks')}
            found = sorted((c for c in buttons_of_heroes if own <= buttons_of_heroes[c] and has_name(c)), key=lambda c: (len(c), c)) if len(own) > 2 else []
            if found and len({of_hero(c) for c in found}) == 1: return found[0]
            return None
        words = [w for w in words if w not in ('Buff', 'Debuff', 'Behavior', 'Armor', 'Carry', 'Damage', 'Increase', 'Decrease', 'Controller', 'Talent')]
        for n in range(len(words), 1, -1):
            part = set(words[:n])
            found = sorted((c for c in buttons_of_heroes if of_hero(c) == hero and part <= buttons_of_heroes[c] and part - set(re.findall(WORDS, hero))), key=lambda c: (len(c), c))
            if found: return found[0]
    DEALT = re.compile(r'DamageDealt\w*')
    # by a number of its own, or by what an accumulator counts
    deals = {b for b in entries['Behavior'] if any(DEALT.fullmatch(x.tag) and (re.search('[1-9]', x.get('value') or '') or x.find('AccumulatorArray') is not None) for _, _, x in fields('Behavior', b))}
    for es in entries['Talent'].values():
        for e in es:
            for x in e.iter('Modifications'):
                get = lambda n: x.get(n) or (x.find(n).get('value') if x.find(n) is not None else None)
                if get('Catalog') == 'Behavior' and DEALT.search(get('Field') or ''): deals.add(get('Entry'))
    # an effect of many heroes is a hero's button only where it has that button's picture; else what all buttons of nobody with its picture are called
    many = {}
    for b, h in on_units: many.setdefault(b, set()).add(h)
    many = {b for b, heroes in many.items() if len(heroes) > 2 and not of_hero(b)}
    def by_picture(b, hero=None):
        for _, v, x in reversed(fields('Behavior', b)):
            if x.tag == 'InfoIcon':
                same = sorted((c for c in icons.get(v.replace('\\', '/').lower(), ()) if has_name(c) and (of_hero(c) or None) == hero), key=lambda c: (len(c), c))
                return same[0] if same and len({(catalog['buttons'].get(c) or catalog['talents'].get(c) or {}).get('name') for c in same}) == 1 else None
    # nor is a mount, a stand-in, or a button of somebody else than the hero in the effect's own name what it is
    nobody = ('SummonMount', 'PlaceholderTalent')
    rows = {(b, h): (button, b in deals) for (b, h), button in on_units.items()
            if b not in many and button not in nobody and (not of_hero(b) or of_hero(button) in (None, of_hero(b)))}
    for b, h in on_units:
        own = b in many and by_picture(b, h)
        if own: rows[(b, h)] = (own, b in deals)
    for (b, h) in list(rows):
        own = shown(b)
        if own: rows[(b, h)] = (own, b in deals)
    named = {b for b, (button, _) in ((b, row) for (b, _), row in rows.items()) if button} - many
    for b in entries['Behavior']:
        if b in named: continue
        own = by_picture(b) if b in many else shown(b) or by_words(b) or (None if of_hero(b) else by_picture(b))
        if own in nobody: own = None
        if own or b in deals: rows[(b, '')] = (own or '', b in deals)
    by_name = {}
    for (b, h), (button, _) in rows.items():
        if button: by_name.setdefault(b, {})[h] = button
    # a condition is told by what it asks for; one of several conditions by all of them, where they lead to one button
    def asked(v, far=0):
        got, talent = {}, None
        for e in entries['Validator'].get(v, ()):
            find = e.find('Find')
            if find is not None and find.get('value') == '0': continue
            for x in e.iter():
                value = x.get('value')
                if not value: continue
                if x.tag in ('Behavior', 'Value') and value in by_name: got.update(by_name[value])
                if x.tag in ('Talent', 'Value') and value in talents_all and has_name(talents_all[value]): talent = talents_all[value]
                if x.tag in ('CombineArray', 'Validator') and far < 4 and value in entries['Validator']:
                    more = asked(value, far + 1)
                    if set(more) == {'*'}: talent = more['*']
                    for h, button in more.items(): got.setdefault(h, button)
        # a talent among the conditions: it is the talent that adds the damage
        return {'*': talent} if talent else got
    # only the conditions a damage effect has for its modifiers
    of_damage = {v for n in entries['Effect'] for _, v, x in fields('Effect', n) if 'Modifier' in x.tag and v in entries['Validator']}
    for v in sorted(of_damage):
        for h, button in asked(v).items(): rows.setdefault((v, '' if h == '*' else h), (button, False))
    # what an accumulator counts: the stacks of a behavior, a talent's; else by its own words
    for a in entries['Accumulator']:
        got = {}
        for _, v, x in fields('Accumulator', a):
            if 'Behavior' in x.tag and v in by_name: got.update(by_name[v])
        words = by_words(a)
        if words: got = {'': words}
        for h, button in got.items(): rows.setdefault((a, h), (button, False))
    # a modifier of a damage effect that asks for nothing (a talent raises its number): by its own name, where the effect has only one such of its kind
    def modifiers(e, seen=()):
        for x in entries['Effect'].get(e, ()):
            parent = x.get('parent')
            if parent and parent not in seen: yield from modifiers(parent, seen + (e,))
            yield from ((m.tag, m.get('index'), m) for m in x if m.tag in ('FlatModifierArray', 'MultiplicativeModifierArray') and m.get('index'))
    for e in entries['Effect']:
        of = {}
        for tag, index, m in modifiers(e):
            asks = [x for x in ('Validator', 'Accumulator') if m.get(x) or m.find(x) is not None or m.find(x + 'Array') is not None]
            of.setdefault((tag, index), set()).update(asks)
        for tag, kind in (('FlatModifierArray', 'flat'), ('MultiplicativeModifierArray', 'part')):
            free = [index for (t, index), asks in of.items() if t == tag and not asks]
            words = set(re.findall(WORDS, free[0])) if len(free) == 1 else set()
            same = sorted((c for c in buttons_of_heroes if words and of_hero(e) and of_hero(c) == of_hero(e) and words <= buttons_of_heroes[c] and has_name(c)), key=lambda c: (len(c), c))
            if same and len({(catalog['buttons'].get(c) or catalog['talents'].get(c) or {}).get('name') for c in same}) == 1: rows[(f'{e}#{kind}', '')] = (same[0], False)
    pathlib.Path(out).write_text(''.join(f'{b}\t{h}\t{button}\t{int(d)}\n' for (b, h), (button, d) in sorted(rows.items())), encoding='utf-8', newline='\n')
    print(len(rows), 'effects upon units and conditions,', len(deals), 'change the damage dealt')
main(*sys.argv[1:5])

# SPDX-License-Identifier: CPAL-1.0
# The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
# "License"); you may not use this file except in compliance with the License. You may obtain a
# copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
# based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
# use of software over a computer network and provide for limited attribution for the Original
# Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
# Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
# ANY KIND, either express or implied. See the License for the specific language governing rights
# and limitations under the License.
# The Original Code is Tank Field (the original project code by Onikri).
# The Initial Developer of the Original Code is Onikri.
# All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
# All Rights Reserved.
