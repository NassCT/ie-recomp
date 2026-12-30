// Browser preview of the Multiplayer side (screenshots, development): "?online" shows a player
// signed in with a character, "?online=new" one without a character yet, "?online=out" the
// sign-in page. "&ie2" adds Inazuma Eleven 2 to the server (roadmap 5.8): its character is on the
// French Tempête de Feu, "&ie2=new" without an IE2 character yet. Never used in the desktop launcher.
import type {
  AccountStatus, OnlineBlock, OnlineCharacter, OnlineCharacters, OnlineClub, OnlineClubsFound, OnlineFriends, OnlineLeaderboard, OnlineLiveMatches,
  OnlineMyMatches, OnlinePreferences, OnlinePreferencesPatch, OnlineServerStatus,
} from "./cloud";
import { inTauri } from "./backend";

export const previewOnline: string | null = !inTauri && typeof location !== "undefined"
  ? new URLSearchParams(location.search).get("online")
  : null;

const previewIe2: string | null = previewOnline !== null ? new URLSearchParams(location.search).get("ie2") : null;
/** The online game chosen on the preview's Multiplayer side. */
let previewGame: "ie1" | "ie2" = "ie1";
export function setPreviewGame(game: "ie1" | "ie2") {
  previewGame = game;
}

const hoursAgo = (h: number) => new Date(Date.now() - h * 3600_000).toISOString();

export function previewStatus(): AccountStatus {
  const signedIn = previewOnline !== "out";
  return {
    configured: true,
    signedIn,
    offline: false,
    serverUrl: "https://api.ierecomp.com",
    policy: { paused: false, minLauncherVersion: "0.1.33", version: "1", onlineEnabled: true },
    profile: signedIn
      ? {
          id: "preview", email: "player@example.com", emailVerified: true, signInMethods: ["password"], totpEnabled: true,
          recoveryCodesRemaining: 8, ageDeclared: true, locale: "en", createdAt: hoursAgo(24 * 30), deletionScheduledFor: null, deviceId: "preview-pc",
        }
      : null,
  };
}

const IE1_LOOKS = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 30];

export const previewServer: OnlineServerStatus = previewIe2 === null ? {
  enabled: true, protocolVersion: 1, games: ["ie1"], cartridges: ["YEEF", "YEEP", "YEEI", "YEES"],
  onlinePlayers: 37, maxPlayers: 50, queueLen: 0, reservedSlots: 2,
} : {
  enabled: true, protocolVersion: 2, games: ["ie1", "ie2"], cartridges: ["YEEF", "YEEP", "YEEI", "YEES", "BEEF", "BEBF"],
  gameDetails: [
    { game: "ie1", cartridges: ["YEEF", "YEEP", "YEEI", "YEES"], looks: IE1_LOOKS, pvp: true, avatar: true, minProtocolVersion: 1 },
    { game: "ie2", cartridges: ["BEEF", "BEBF"], looks: [1], pvp: false, avatar: false, minProtocolVersion: 2 },
  ],
  onlinePlayers: 37, maxPlayers: 50, queueLen: 0, reservedSlots: 2,
};

function basePreviewCharacter(): OnlineCharacter | null {
  if (previewOnline === "new" || previewOnline === "out") return null;
  if (previewGame === "ie2") {
    if (previewIe2 === "new") return null;
    return {
      id: "c-ie2", game: "ie2", cartridge: "BEEF", name: "Mark", teamName: "Raimon", mapId: 3, createdAt: hoursAgo(24 * 2),
      save: { version: 3, sha256: "", savedAt: hoursAgo(5), summary: { player: "Mark", team: "Raimon", chapter: 1, level: 4, members: 12, play_frames: 60 * 60 * 60 * 2 } },
      look: 1, looks: [1],
    };
  }
  return {
    id: "c-me", game: "ie1", cartridge: "YEEF", name: "Mark", teamName: "Raimon", mapId: 12, createdAt: hoursAgo(24 * 12),
    save: { version: 14, sha256: "", savedAt: hoursAgo(3), summary: { player: "Mark", team: "Raimon", chapter: 4, level: 23, members: 14, play_frames: 60 * 60 * 60 * 11 + 60 * 60 * 42 } },
    look: 10, looks: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 30],
  };
}

const previewSlots: Partial<Record<"ie1" | "ie2", string | null>> = {};
export function setPreviewCharacter(game: "ie1" | "ie2", id: string | null) {
  previewSlots[game] = id;
}
export function previewCharacter(): OnlineCharacter | null {
  const base = basePreviewCharacter();
  return base && previewSlots[previewGame] === "c-me2" ? {
    ...base, id: "c-me2", name: "Nelly", teamName: "Occult", look: 1,
    save: { version: 1, sha256: "", savedAt: hoursAgo(70), summary: { player: "Nelly", team: "Occult", chapter: 2, level: 9, members: 11, play_frames: 3600 * 60 * 4 } },
  } : base;
}

export function previewCreate(cartridge: string, name: string, teamName: string, look: number): OnlineCharacter {
  return {
    id: "c-me", game: previewGame, cartridge, name, teamName, mapId: 0, createdAt: new Date().toISOString(), save: null,
    look, looks: previewGame === "ie2" ? [1] : IE1_LOOKS,
  };
}

export function previewCharacters(): OnlineCharacters | null {
  const c = basePreviewCharacter();
  if (!c) return null;
  const slot = (id: string, n: number, name: string, teamName: string, chapter: number, level: number, hours: number) => ({
    id, game: c.game, slot: n, cartridge: c.cartridge, name, teamName, look: 1, lastPlayedAt: hoursAgo(hours), deleteAfter: null, connected: false,
    save: { chapter, level, playFrames: 3600 * 60 * chapter * 2, savedAt: hoursAgo(hours) },
  });
  return { characters: [slot(c.id, 1, c.name, c.teamName, 4, 23, 3), slot("c-me2", 2, "Nelly", "Occult", 2, 9, 70)], maxPerGame: 3, deletionDays: 7 };
}

export const previewBlocks: OnlineBlock[] = [{ accountId: "b1", characterId: "c9", name: "Spammer", createdAt: hoursAgo(50) }];

export function previewFindClubs(search: string): OnlineClubsFound {
  const clubs = [
    { id: "club-2", name: "Royal Eleven", tag: "ROY", leaderName: "Jude", members: 31 },
    { id: "club-3", name: "Zeus", tag: "ZEUS", leaderName: "Byron", members: 50 },
  ];
  const q = search.trim().toLowerCase();
  return { maxMembers: 50, clubs: clubs.filter((c) => c.name.toLowerCase().includes(q) || c.tag.toLowerCase().startsWith(q)) };
}

export const previewFriends: OnlineFriends = {
  friends: [
    { id: "f1", characterId: "c1", name: "Axel", cartridge: "YEEP", online: true, mapId: 4, channelId: 1, since: hoursAgo(80) },
    { id: "f2", characterId: "c2", name: "Jude", cartridge: "YEEI", online: false, mapId: null, channelId: null, since: hoursAgo(200) },
  ],
  incomingRequests: [{ id: "r1", characterId: "c3", name: "Nathan", cartridge: "YEES", createdAt: hoursAgo(2) }],
  outgoingRequests: [],
};

export const previewClub: OnlineClub = {
  id: "club-1", name: "Inazuma Kick", tag: "IK", leaderCharacterId: "c-me", myRole: "leader", createdAt: hoursAgo(24 * 9),
  members: [
    { characterId: "c-me", name: "Mark", cartridge: "YEEF", role: "leader", online: true, joinedAt: hoursAgo(24 * 9) },
    { characterId: "c1", name: "Axel", cartridge: "YEEP", role: "officer", online: true, joinedAt: hoursAgo(24 * 8) },
    { characterId: "c2", name: "Jude", cartridge: "YEEI", role: "member", online: false, joinedAt: hoursAgo(24 * 5) },
  ],
};

export const previewLeaderboard: OnlineLeaderboard = {
  season: 1,
  entries: [
    { rank: 1, characterId: "c1", name: "Axel", cartridge: "YEEP", elo: 1284, wins: 21, losses: 6, draws: 2, updatedAt: hoursAgo(1) },
    { rank: 2, characterId: "c-me", name: "Mark", cartridge: "YEEF", elo: 1192, wins: 14, losses: 7, draws: 3, updatedAt: hoursAgo(3) },
    { rank: 3, characterId: "c2", name: "Jude", cartridge: "YEEI", elo: 1103, wins: 9, losses: 8, draws: 1, updatedAt: hoursAgo(20) },
  ],
};

export const previewMyMatches: OnlineMyMatches = {
  rating: { season: 1, elo: 1192, wins: 14, losses: 7, draws: 3 },
  matches: [
    { id: "m1", mode: "ranked", status: "completed", opponentCharacterId: "c2", opponentName: "Jude", opponentCartridge: "YEEI", myScore: 3, opponentScore: 1, eloDelta: 14, createdAt: hoursAgo(4), finishedAt: hoursAgo(3.7) },
    { id: "m2", mode: "friendly", status: "completed", opponentCharacterId: "c1", opponentName: "Axel", opponentCartridge: "YEEP", myScore: 2, opponentScore: 2, eloDelta: 0, createdAt: hoursAgo(26), finishedAt: hoursAgo(25.6) },
  ],
};

export const previewLive: OnlineLiveMatches = { activeCount: 0, totalSpectators: 0, matches: [] };

let previewPrefs: OnlinePreferences = {
  appearOffline: false, friendRequests: "everyone", friendOnlineNotify: true, defaultChatChannel: "local",
  showNames: true, chatBubbles: true, chatRestrictedByAge: false,
};

export function previewPreferences(): OnlinePreferences {
  return { ...previewPrefs };
}

export function previewSetPreferences(patch: OnlinePreferencesPatch): OnlinePreferences {
  previewPrefs = { ...previewPrefs, ...patch };
  return { ...previewPrefs };
}
