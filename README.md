# KSTV Hub Bot (Rust)

Réécriture en Rust du bot Killerstorn, en fusionnant progressivement les
fonctionnalités de `killerbot` (JS) et `gakuran-gang-bot` (JS), selon le
cahier des charges KSTV Hub.

## Phase 1 (ce squelette) : Onboarding — section 1 du cahier des charges

Implémenté :
- 1.1 — DM de bienvenue
- 1.2 — Vérification par calcul (salon privé temporaire, essais limités, délai,
  limite de vérifications simultanées, expulsion en cas d'échec)
- 1.3 — Choix des plateformes (menu déroulant multi-sélection)
- 1.4 — Choix des jeux par plateforme (menu déroulant par plateforme choisie)
- 1.5 — Saisie des pseudos (modal, obligatoire pour Roblox, un champ par jeu
  pour les autres plateformes)

**Simplifications assumées pour ce premier jet** (à affiner ensemble) :
- Le rôle attribué en fin d'onboarding est cherché par son **nom** ("Vérifié")
  plutôt que par un ID configurable — à changer une fois les rôles définitifs
  du serveur connus.
- La **file d'attente** au-delà de 30 vérifications simultanées prévient le
  membre mais ne relance pas encore automatiquement la création du salon dès
  qu'une place se libère (pas de job périodique pour l'instant).
- Le **ticket de création de jeu** (`demande_creation_jeux_...`) n'a que sa
  fonction de nommage de salon posée (`games::creation_ticket_channel_name`) ;
  le vrai flow d'ouverture de ticket viendra avec le module `ticketSystem`.
- Le DM personnalisé via clé Gemini (mentionné en 1.1) n'est pas encore câblé
  — ce sera fait avec le module `chat-ia`.

## Setup

### Déploiement portable (Docker)

1. Copie `.env.example` vers `.env` et renseigne au minimum `DISCORD_TOKEN`.
2. Lance `docker compose up -d --build`.

Le conteneur embarque FFmpeg et PostgreSQL est inclus dans `compose.yaml` : aucun chemin Windows ni installation locale n'est nécessaire chez l'hébergeur.

1. Copie `.env.example` en `.env` et remplis `DISCORD_TOKEN` et `DATABASE_URL`.
2. Assure-toi d'avoir une base PostgreSQL qui tourne (locale ou hébergée).
3. Dans le Developer Portal Discord, active les **Privileged Gateway Intents**
   suivants pour ton application : `SERVER MEMBERS INTENT` et
   `MESSAGE CONTENT INTENT` (sans ça, `guild_member_addition` et la lecture
   des réponses au calcul de vérification ne fonctionneront pas).
4. `cargo build` (télécharge et compile les dépendances)
5. `cargo run`

Les migrations SQL (`/migrations`) sont appliquées automatiquement au démarrage.

## Structure

```
src/
  main.rs          — point d'entrée, event handlers Discord
  config.rs        — chargement de la config (.env)
  db/               — connexion PostgreSQL + migrations
  onboarding/
    mod.rs          — orchestrateur du flow d'onboarding
    welcome.rs       — 1.1 DM de bienvenue
    verification.rs  — 1.2 salon + calcul + essais/délai
    platforms.rs      — 1.3 menu de sélection des plateformes
    games.rs           — 1.4 menus de sélection des jeux
    interactions.rs     — routage des interactions (menus, modals)
    finalize.rs          — attribution du rôle "Vérifié"
    data.rs               — listes statiques plateformes/jeux
```

## Prochaines étapes possibles

- Système contribuable (rangs payants, section 3)
- Casino virtuel (section 2.1)
- Matchmaking par jeu (section 4)
- Salons communautaires + vocaux dynamiques (section 2)
- Migration des modules existants de `killerbot` (anti-raid, warns, tickets,
  giveaways...) et `gakuran-gang-bot` (profils, hiérarchie, recrutement...)
