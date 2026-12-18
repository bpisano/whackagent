# Phrasing

How sentences are built in a PR body: overview, folds, To test. On top of **voice → Human style**, **Tics**. Each rule: ❌ from a real PR, ✅ the fix.

## Names

- **Real names only**: a code element, a tech (Room, backend, UI), a glossary term or screen. Never a coined name or metaphor.
  - ❌ `la composition s'ouvre` · `la sync KMP récupère la séance`
  - ✅ `le Détail d'une séance custom s'ouvre` · `le use case UseCases.syncCustomSessions() récupère les séances`
- **Screen missing from glossary Screens** → never name it yourself: view type, then a `+` row (**voice → Learning**).
- **One word a thing**, the glossary one, everywhere. Code keeps its own name.
  - ❌ `séances validées` here, `séances enregistrées` there
  - ✅ `séances enregistrées` everywhere, `.validated` in code
- **Code word never translated**: borrow, `giveBack`, idle.

## Sentences

- **Comparison** → `comme X`.
  - ❌ `deux cas, miroir de CustomSession.Id côté KMP`
  - ✅ `deux cas, comme CustomSession.Id côté KMP`
- **The fact, no extra nuance**: no `toujours`, `un seul`, doubled `ne … que`.
  - ❌ `portait un seul String, toujours l'id d'un brouillon`
  - ✅ `ne contenait que l'id d'un brouillon`
- **Not simple to say → cut.**
  - ❌ `Tous les écrans custom le font circuler sans jamais choisir entre les deux` · `Callers : seul l'état du registre change de clé.`
  - ✅ *(cut)*
- **A case** → `Si …, …`, never `<case> : <result>` or `<case> → <result>`.
  - ❌ `Adresse nouvelle : groupe créé, connexion ouverte.` · `Brouillon incomplet → À compléter`
  - ✅ `Si l'adresse est nouvelle, le registre crée le groupe et ouvre la connexion.` · `Un brouillon incomplet affiche À compléter.`
- **Concrete subject**, never `on` / `we`.

## Part titles

- Start with the situation: `Comment` / `Quand` / `Si` + subject + verb, no comma, no `?`. The user acts → `Lorsque l'utilisateur …`.
  - ❌ `Quand une séance enregistrée s'ouvre` · `Quand Mes séances s'ouvre`
  - ✅ `Lorsque l'utilisateur ouvre une séance enregistrée` · `Lorsque l'utilisateur ouvre Mes séances`

## Overview

- **One scenario → no title**: the PR title says it. Several → one bold title each, a sentence.
  - ❌ `**Séance enregistrée sur Android, ouverte sur iOS**`
  - ✅ *(no title)*
- **Step** = `Lorsque <actor> <action>, <what happens>`, plain words. Next steps: what happens next.
  - ❌ `Mes séances s'ouvre : .onAppear observe UseCases.observeCustomSessionList() et lance UseCases.syncCustomSessions() une fois, sans attendre.`
  - ✅ `Lorsque l'utilisateur ouvre Mes séances, l'écran affiche les séances stockées et lance la sync.`
- **Code = subject of a step**, never a chain of calls.
  - ❌ `Le tap envoie .tapItem(.custom(.validated(id))), la composition s'ouvre sur FPCustomSession.ID.validated.`
  - ✅ `Lorsque l'utilisateur tape la séance, le Détail d'une séance custom s'ouvre.`
  - ❌ `Un mail arrive : AddressChangeFanOut relit le groupe et envoie le lot à PushDispatcher pour A, puis pour B.`
  - ✅ `Lorsqu'un mail arrive, AddressChangeFanOut envoie une push pour A, puis pour B.`

## To test

- **Check** = an action, then what the screen shows. Never an untestable negation.
  - ❌ `Challenge à 2 passages ou plus → « N passages dans le mois »` · `Aucun chemin ne retire une carte`
  - ✅ `Ouvrir un challenge à 2 passages → la carte affiche « 2 passages dans le mois »`
- **One `→` a check**: steps before it, as a sentence.
  - ❌ `- [ ] Ajouter + → Circuit → cocher 2 exos → Créer → la sheet s'ouvre`
  - ✅ `- [ ] Cocher 2 exos, puis taper Créer → la sheet s'ouvre`
- **Prerequisite** (account, data) → own sentence, under the path line.
  - ❌ `Accueil → Ton challenge en cours, compte avec un challenge mensuel à 1 passage`
  - ✅ `Accueil → Ton challenge en cours` then `Il faut un compte avec un challenge mensuel à 1 passage.`
