// The words of the window in English. `es.ts` must have the same shape.
import type { Category } from "../bindings/Category";
import type { Caution } from "../bindings/Caution";
import type { Confidence } from "../bindings/Confidence";
import type { Counts } from "../bindings/Counts";
import type { Failure } from "../bindings/Failure";
import type { Hint } from "../bindings/Hint";
import type { Lock } from "../bindings/Lock";
import type { Reason } from "../bindings/Reason";
import type { Status } from "../bindings/Status";
import type { ZoneName } from "../bindings/ZoneName";
import { elapsed, formatBytes, formatCount, formatDate } from "../format";
import type { ParsedProblem, PlainProblem } from "../problems";

const LOCALE: string = "en-GB";
const size = (bytes: number) => formatBytes(bytes, LOCALE);
const count = (number: number) => formatCount(number, LOCALE);
const plural = (number: number, one: string, many: string) =>
  `${count(number)} ${number === 1 ? one : many}`;

/** «today», «3 days ago», «1 year and 2 months ago». */
const ago = (from: number, now: number): string => {
  const { years, months, days } = elapsed(from, now);
  if (days === 0) return "today";
  if (days === 1) return "yesterday";
  if (days < 14) return `${count(days)} days ago`;
  if (years === 0 && months === 0)
    return `${plural(Math.floor(days / 7), "week", "weeks")} ago`;
  if (years === 0) return `${plural(months, "month", "months")} ago`;
  const yearText = plural(years, "year", "years");
  return months === 0
    ? `${yearText} ago`
    : `${yearText} and ${plural(months, "month", "months")} ago`;
};

/** «today», or «on 3 March 2024 (9 months ago)». */
const on = (at: number, now: number): string => {
  const near = elapsed(at, now).days < 2;
  return near ? ago(at, now) : `on ${formatDate(at, LOCALE)} (${ago(at, now)})`;
};

const zones: Record<ZoneName, string> = {
  windows: "Windows",
  programs: "installed programs",
  programData: "program data",
  programDocuments: "a program's folder in Documents",
  cloud: "synchronised with the cloud",
  userFolder: "a main folder",
  diskSystem: "disk system",
  review: "the review folder",
  userChoice: "protected by you",
};

const problems: Record<PlainProblem, string> = {
  missing: "it is no longer there",
  changed: "it changed after the decision",
  in_use: "it is open in another program",
  access_denied: "Windows does not allow it",
  unreadable: "parts of it cannot be read",
  name_taken: "something has that name already",
  already_there: "it is already there",
  into_itself: "the destination is inside it",
  destination_leaving: "the destination is leaving too",
  contains_kept: "it holds something you want to keep",
  contains_blocked: "it holds something that could not leave",
  disk_missing: "its disk is not connected",
  through_link: "it is reached through a link",
  risk_not_checked: "moving it could break something",
  origin_moved: "its folder has moved",
  unclear: "the disk is not as expected",
  disk_full: "the disk is full",
};

const categories: Record<Category, string> = {
  image: "Images",
  video: "Videos",
  audio: "Audio",
  document: "Documents",
  text: "Text",
  archive: "Archives",
  installer: "Installers",
  code: "Code",
  tab: "Tabs",
  other: "Other",
};

/** What a file is, to count them: «7 more audio files». */
const many: Record<Category, string> = {
  image: "images",
  video: "videos",
  audio: "audio files",
  document: "documents",
  text: "text files",
  archive: "archives",
  installer: "installers",
  code: "code files",
  tab: "tabs",
  other: "files",
};

const category: Record<Category, string> = {
  image: "Image",
  video: "Video",
  audio: "Audio",
  document: "Document",
  text: "Text",
  archive: "Archive",
  installer: "Installer",
  code: "Code",
  tab: "Tab",
  other: "File",
};

const lockText = (lock: Lock): string => {
  switch (lock.kind) {
    case "risky":
      return "It cannot be moved yet: moving it could break something";
    case "otherDisk":
      return "The proposal is on another disk; moving between disks comes later";
    case "alreadyThere":
      return "An identical copy is already in that folder";
    case "holdsProtected":
      return `It holds something protected: ${zones[lock.reason]}`;
    case "unreadable":
      return "Parts of it cannot be read";
  }
};

export const en = {
  locale: LOCALE,
  spanish: false,

  nav: {
    start: "Start",
    review: "Review",
    history: "History",
    settings: "Settings",
  },
  languages: { auto: "Same as Windows", es: "Español", en: "English" },
  choice: { keep: "Keep", out: "Out", move: "Move", later: "Later" },
  choiceMeans: {
    keep: "Stays where it is",
    out: "To the review folder",
    move: "To another folder",
    later: "Back in the next session",
  },
  close: "Close",
  cancel: "Cancel",
  working: "Working…",

  opening: "Opening SwipeSort…",
  brokenTitle: "SwipeSort could not open its data",
  brokenText:
    "Nothing has been changed on the disk. This is what Windows said:",

  start: {
    title: "What do we sort today?",
    text: "Pick a place. Nothing changes on the disk until you apply a batch, and nothing leaves the review folder without asking twice.",
    place: "Place",
    places: {
      downloads: "Downloads",
      desktop: "Desktop",
      documents: "Documents",
      pictures: "Pictures",
      music: "Music",
      videos: "Videos",
      disk: "Disk",
      folder: "Folder",
    },
    otherFolder: "Another folder…",
    chooseFolder: "Choose a folder to sort",
    show: "What to show",
    allTypes: "All types",
    folders: "Folders and projects too",
    formats: "Only these formats",
    formatsHint: "pdf, wav, jpg…",
    minSize: "At least (MB)",
    goal: "Goal",
    goals: {
      none: "No goal",
      minutes: (minutes: number) => `${count(minutes)} minutes`,
      cards: (cards: number) => `${count(cards)} cards`,
      space: (bytes: number) => `Free ${size(bytes)}`,
    },
    mode: "Mode",
    modes: { sort: "What is new", revisit: "What I kept or left for later" },
    go: "Start",
    resumeTitle: "Pick up where you left off",
    resumeText: (folder: string, decided: number) =>
      `${folder}: ${plural(decided, "card", "cards")} decided so far.`,
    resume: "Carry on",
    cutTitle: "A batch was cut off",
    cutText: (waiting: number, unreachable: number) =>
      `${plural(waiting, "step was", "steps were")} not taken` +
      (unreachable > 0
        ? `, ${count(unreachable)} on a disk that is not connected.`
        : "."),
    finish: "Finish it",
    undoIt: "Undo it",
    pending: (decided: number) =>
      `${plural(decided, "decision is", "decisions are")} waiting to be applied.`,
    seeBatch: "See the batch",
    inReview: (bytes: number) =>
      `In review: ${size(bytes)}. That space is not free yet.`,
    freed: (bytes: number) => `Freed for real: ${size(bytes)}.`,
    remind:
      "Something has been in review for more than 30 days. Have a look when you can.",
    openReview: "Open the review",
    warnings: "Some settings were not valid; their default values are used:",
    diskTitle: "This is a whole disk",
    diskText:
      "Sorting a whole disk takes long and mixes everything together. A main folder is easier to finish:",
    diskGo: "Sort the whole disk",
  },

  deck: {
    cards: "Cards",
    batch: "Batch",
    inReview: "In review",
    scanning: "Still reading the folder…",
    end: "End session",
    filters: "Filters",
    applyFilters: "Show",
    up: "Go back up",
    emptyTitle: "Nothing left here",
    emptyText: "Every card of this place is decided.",
    waitingText: "Looking for more cards…",
    hidden: (hidden: number) =>
      `${plural(hidden, "thing was", "things were")} decided before and do not come back.`,
    applyNow: (decided: number) => `Apply the batch (${count(decided)})`,
    undo: "Undo",
    choose: "Choose folder",
    info: "Information",
    open: "Open",
    explorer: "Show in Explorer",
    enter: "Step in",
    play: "Play",
    rename: "Rename",
    goalReached: "Goal reached. Carry on, or end the session.",
    nothingToUndo:
      "Nothing to undo in this session. Older decisions are in the history.",
    taken: "Taken back.",
    noProposal: "No proposal: choose a folder.",
    willBeCalled: (name: string) => `It will be called «${name}»`,
    outTitle: "Set this project aside?",
    outText:
      "It goes to the review folder with everything it holds. Nothing is deleted.",
    renameTitle: "That name is taken",
    renameText: (name: string) =>
      `There is a different file with this name in that folder. This one will be called «${name}».`,
    renameGo: "Move it with that name",
    renameAny:
      "There is a different file with this name in that folder. This one will get a number after its name.",
    newNameTitle: "A new name",
    newNameLabel: "Name",
    newNameText:
      "It stays in its folder. The name changes when the batch is applied, and it can be undone.",
    newNameGo: "Rename",
    renameGroup: "A group cannot be renamed as a whole.",
    cannotPlay: (open: string) =>
      `This format cannot be played here: «${open}» plays it with its own program.`,
    keyNames: {
      ArrowRight: "→",
      ArrowLeft: "←",
      ArrowUp: "↑",
      ArrowDown: "↓",
      " ": "Space",
      Enter: "Enter",
    } as Record<string, string>,
  },

  card: {
    category: (value: Category | null) => (value ? category[value] : "File"),
    folder: "Folder",
    link: "Link",
    projects: {
      git: "Git repository",
      git_worktree: "Git worktree",
      python_environment: "Python environment",
      reaper: "REAPER project",
      music: "Music project",
      game: "Game",
      media: "Media library",
      code: "Code project",
      portable_program: "Portable program",
    } as Record<string, string>,
    group: (total: number, month: string) =>
      `${count(total)} screenshots from ${month}`,
    groupKind: "Group",
    files: (files: number) => plural(files, "file", "files"),
    in: (folder: string) => `in ${folder}`,
    top: "at the top of the folder",
    modified: (date: string) => `modified on ${date}`,
    changed: (date: string) => `last change on ${date}`,
  },

  hint: (hint: Hint, now: number = Date.now()): string => {
    switch (hint.kind) {
      case "downloaded":
        return `Downloaded from ${hint.from ?? "the internet"} ${on(hint.at, now)}`;
      case "arrived":
        return `On this computer since ${on(hint.at, now).replace(/^on /, "")}`;
      case "extractedNextTo":
        return `There is a folder called «${hint.folder}» next to it: it looks extracted`;
      case "oldInstaller":
        return `An installer that has not changed since ${ago(hint.since, now)}`;
      case "untouched":
        return `Not changed since ${ago(hint.since, now)}`;
      case "recent":
        return `Edited ${ago(hint.since, now)}`;
      case "inUse":
        return "Open in another program right now";
      case "neighbours":
        return `${count(hint.count)} more ${many[hint.category]} in this folder`;
      case "decisions":
        return `Of ${count(hint.total)} like this, you kept ${count(hint.kept)}, set aside ${count(hint.out)}, moved ${count(hint.moved)} and left ${count(hint.later)} for later`;
      case "projects":
        return `It holds ${plural(hint.count, "project", "projects")}`;
      case "unreadable":
        return `${plural(hint.count, "thing", "things")} inside cannot be read`;
      case "link":
        return "It is a link: it points somewhere else";
    }
  },

  caution: (caution: Caution): string => {
    switch (caution.kind) {
      case "big":
        return `It is big: ${size(caution.bytes)} in ${plural(caution.files, "file", "files")}`;
      case "musicProject":
        return "A music project: check that you have a copy";
      case "repository":
        return "A code repository: check that everything is pushed";
      case "holdsProjects":
        return `It holds ${plural(caution.count, "project", "projects")}`;
    }
  },

  lock: lockText,

  reason: (reason: Reason): string => {
    switch (reason.kind) {
      case "habit":
        return `You moved ${count(reason.times)} of ${count(reason.of)} like this here`;
      case "screenshot":
        return "It is a screenshot";
      case "photo":
        return reason.from === "inside"
          ? `A photo taken in ${reason.year}`
          : reason.from === "name"
            ? `A photo from ${reason.year}, by its name`
            : `A photo from ${reason.year}, by when it changed`;
      case "document":
        return "It is a document";
      case "recording":
        return "It is a recording";
      case "tab":
        return "It is a tab";
      case "musicProject":
        return "It is a music project";
      case "project":
        return "It is a project";
      case "portable":
        return "It is a portable program";
    }
  },

  confidence: { low: "a guess", medium: "likely", high: "sure" } as Record<
    Confidence,
    string
  >,

  zone: (zone: ZoneName) => zones[zone],

  problem: (problem: ParsedProblem): string => {
    switch (problem.kind) {
      case "plain":
        return problems[problem.name];
      case "protected":
        return `protected: ${zones[problem.zone]}`;
      case "containsProtected":
        return `it holds something protected: ${zones[problem.zone]}`;
      case "system":
        return `Windows error ${problem.code}`;
      case "unknown":
        return problem.text;
    }
  },

  failure: (failure: Failure): string => {
    switch (failure.code) {
      case "noSession":
        return "There is no session open.";
      case "unknownCard":
        return "That card is no longer on the table.";
      case "unknownPlace":
        return "That place is not on the list.";
      case "protected":
        return failure.zone
          ? `That folder is protected: ${zones[failure.zone]}.`
          : "That folder is protected.";
      case "invalidDestination":
        return "That destination is not valid.";
      case "locked":
        return failure.lock ? lockText(failure.lock) : failure.detail;
      case "needsConfirmation":
        return "It has to be confirmed first.";
      case "setting":
        return `The setting ${failure.setting ?? ""} is not valid.`;
      case "emptyBatch":
        return "The batch is empty.";
      case "invalidName":
        return 'Windows does not accept that name: it cannot be empty, end in a dot or hold \\ / : * ? " < > |.';
      case "nameTaken":
        return "Something in that folder already has that name.";
      case "sameName":
        return "That is its own name. Changing only capitals is not possible yet.";
      case "store":
        return `The database failed: ${failure.detail}`;
      default:
        return failure.detail;
    }
  },

  info: {
    title: "Information",
    where: "Folder",
    created: "Created",
    modified: "Modified",
    changed: "Last real change",
    size: "Size",
    holds: (files: number, folders: number) =>
      `${plural(files, "file", "files")} in ${plural(folders, "folder", "folders")}`,
    kinds: "What it holds",
    biggest: "The biggest",
    partial: "It is too big to count everything: these are the first entries.",
    proposal: "Proposal",
    sure: (confidence: string) => `How sure: ${confidence}`,
    bytes: (bytes: number) => `${count(bytes)} bytes`,
  },

  picker: {
    title: "Where does it go?",
    search: "Search a folder",
    help: "1–9 for the favourites, Enter for the first one.",
    created: "will be created",
    none: "No folder matches.",
    proposal: "Proposal",
    name: "Name there",
  },

  summary: {
    title: "Batch summary",
    text: "Nothing has changed on the disk yet. Go over the decisions, correct any of them and apply them together.",
    toReview: (bytes: number) => `To review: ${size(bytes)}`,
    toMove: (bytes: number) => `To move: ${size(bytes)}`,
    change: "Change",
    renamed: "New name",
    withdraw: "Take it out of the batch",
    blocked: (reason: string) => `It will not be done: ${reason}`,
    apply: (decisions: number) =>
      `Apply ${plural(decisions, "decision", "decisions")}`,
    back: "Back to the cards",
    empty: "The batch is empty.",
    careTitle: "Some of these need care",
    careText: "Check them before applying:",
    careGo: "Apply",
  },

  applied: {
    title: "Batch applied",
    text: (out: number, bytes: number, moved: number) => {
      const parts = [];
      if (out > 0)
        parts.push(
          `${plural(out, "thing", "things")} to review (${size(bytes)})`,
        );
      if (moved > 0) parts.push(`${plural(moved, "thing", "things")} moved`);
      return parts.length > 0
        ? `${parts.join(" and ")}.`
        : "Nothing had to change on the disk.";
    },
    review: "What went to review still takes space until you empty it.",
    failedTitle: "Could not be moved",
    failedText: "They stay where they were, and their cards will come back.",
    save: "Save the list",
    saveTitle: "Save the list of what could not be moved",
    saved: "List saved.",
    undo: "Undo this batch",
    undoTitle: "Undo this batch?",
    undoText: "Everything it moved goes back where it was.",
    carryOn: "Carry on",
    inventory: (reason: string) =>
      `The note inside the review folder could not be written: ${reason}. The history keeps everything.`,
  },

  review: {
    title: "Review folder",
    text: "What you set aside waits here, on its own disk, with a note of where it was.",
    totals: (items: number, bytes: number) =>
      `${plural(items, "thing", "things")}, ${size(bytes)}. That space is not free yet.`,
    freed: (bytes: number) => `Freed so far: ${size(bytes)}.`,
    from: (folder: string) => `from ${folder}`,
    all: "Select all",
    none: "Select none",
    send: (items: number) => `Send ${count(items)} to the Recycle Bin`,
    sendTitle: "Send to the Recycle Bin?",
    sendText: (items: number, bytes: number) =>
      `${plural(items, "thing leaves", "things leave")} the review folder (${size(bytes)}) for the Recycle Bin of Windows, where you can still restore ${items === 1 ? "it" : "them"}.`,
    sendGo: "Send to the Recycle Bin",
    forGoodTitle: "These would be deleted for good",
    forGoodText:
      "The Recycle Bin of their disk cannot take them. If you go on they are deleted and cannot be restored.",
    forGoodGo: "Delete them for good",
    keep: "Keep them in review",
    recycled: (items: number) =>
      `${plural(items, "thing", "things")} sent to the Recycle Bin.`,
    deleted: (items: number) =>
      `${plural(items, "thing", "things")} deleted for good.`,
    stayed: (items: number) =>
      `${plural(items, "thing stays", "things stay")} in review.`,
    empty: "Nothing in review.",
  },

  history: {
    title: "History",
    text: "Every decision, the newest first. Undoing puts things back where they were.",
    status: {
      pending: "Waiting in the batch",
      applied: "Done",
      failed: "Could not be done",
      undone: "Undone",
      withdrawal: "Taken back",
      trashed: "In the Recycle Bin",
      nothingToDo: "Nothing to do",
    } as Record<Status, string>,
    undo: "Undo",
    undoBatch: "Undo its batch",
    export: "Export to CSV",
    exportTitle: "Export the history",
    exported: "History saved.",
    more: "Show more",
    empty: "No decisions yet.",
    undone: (done: number) => `${plural(done, "step", "steps")} undone.`,
    to: (folder: string) => `to ${folder}`,
  },

  settings: {
    title: "Settings",
    text: "They are kept in config.toml, next to the program, which can also be edited by hand.",
    language: "Language",
    batchSize: "Decisions per batch",
    batchSizeHelp: "Between 10 and 1000.",
    root: "Folder of destinations",
    rootHelp: "Where the folders of each theme are.",
    documents: "Documents",
    useDocuments: "Use Documents",
    change: "Change…",
    chooseRoot: "Choose the folder of destinations",
    protected: "Protected folders",
    protectedHelp:
      "SwipeSort never touches them, besides those of Windows and the programs.",
    add: "Add…",
    chooseProtected: "Choose a folder to protect",
    remove: "Remove",
    nothingProtected: "None yet.",
    keys: "Keys",
    pressKey: "Press a key…",
    keyTaken: (action: string) => `That key is already used for ${action}.`,
    actions: {
      keep: "Keep",
      out: "Out",
      move: "Move",
      later: "Later",
      choose: "Choose folder",
      undo: "Undo",
      info: "Information",
      open: "Open",
      explorer: "Show in Explorer",
      enter: "Step in",
      play: "Play",
      rename: "Rename",
    },
    themes: "Theme folders",
    themeNames: {
      screenshots: "Screenshots",
      photos: "Photos and videos",
      documents: "Documents",
      recordings: "Recordings",
      tabs: "Tabs",
      musicProjects: "Music projects",
      projects: "Projects",
      portable: "Portable programs",
    },
    save: "Save",
    saved: "Settings saved.",
  },

  ended: {
    title: "Session ended",
    text: (counts: Counts) =>
      `You decided ${plural(counts.kept + counts.out + counts.moved + counts.later, "card", "cards")}: ${count(counts.kept)} kept, ${count(counts.out)} set aside (${size(counts.outBytes)}), ${count(counts.moved)} moved and ${count(counts.later)} for later.`,
    pending: "Decisions not applied yet wait in the batch for next time.",
    home: "Back to the start",
  },

  categories,
};

export type Words = typeof en;
