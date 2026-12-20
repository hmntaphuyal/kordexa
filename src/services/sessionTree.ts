import type { SavedSession, SessionFolder } from '../types/session';

export interface SessionTreeNode {
  folder: SessionFolder;
  children: SessionTreeNode[];
  sessions: SavedSession[];
}

export interface SessionTreeModel {
  nodes: SessionTreeNode[];
  rootSessions: SavedSession[];
  visibleSessionCount: number;
  totalSessionCount: number;
}

function compareByName(a: { name: string }, b: { name: string }): number {
  return a.name.localeCompare(b.name);
}

function buildFullNodes(
  folders: SessionFolder[],
  sessions: SavedSession[],
  parentId: string | null,
): SessionTreeNode[] {
  return folders
    .filter((folder) => folder.parentId === parentId)
    .sort(compareByName)
    .map((folder) => ({
      folder,
      children: buildFullNodes(folders, sessions, folder.id),
      sessions: sessions.filter((session) => session.folderId === folder.id).sort(compareByName),
    }));
}

function sessionMatches(session: SavedSession, query: string): boolean {
  const haystack = `${session.name} ${session.host}:${session.port} ${session.host}`.toLowerCase();
  return haystack.includes(query);
}

function filterNode(node: SessionTreeNode, query: string): SessionTreeNode | null {
  if (node.folder.name.toLowerCase().includes(query)) {
    return node;
  }

  const children = node.children
    .map((child) => filterNode(child, query))
    .filter((child): child is SessionTreeNode => child !== null);
  const sessions = node.sessions.filter((session) => sessionMatches(session, query));

  if (children.length === 0 && sessions.length === 0) {
    return null;
  }

  return { folder: node.folder, children, sessions };
}

function countSessions(nodes: SessionTreeNode[]): number {
  return nodes.reduce(
    (total, node) => total + node.sessions.length + countSessions(node.children),
    0,
  );
}

/**
 * Builds the hierarchical folder/session tree and applies the optional
 * name/host filter. Shared by the sidebar and future persistence layers.
 */
export function buildSessionTree(
  folders: SessionFolder[],
  sessions: SavedSession[],
  filter: string,
): SessionTreeModel {
  const nodes = buildFullNodes(folders, sessions, null);
  const rootSessions = sessions.filter((session) => session.folderId === null).sort(compareByName);
  const query = filter.trim().toLowerCase();

  if (!query) {
    return {
      nodes,
      rootSessions,
      visibleSessionCount: sessions.length,
      totalSessionCount: sessions.length,
    };
  }

  const filteredNodes = nodes
    .map((node) => filterNode(node, query))
    .filter((node): node is SessionTreeNode => node !== null);
  const filteredRootSessions = rootSessions.filter((session) => sessionMatches(session, query));
  const visibleSessionCount = countSessions(filteredNodes) + filteredRootSessions.length;

  return {
    nodes: filteredNodes,
    rootSessions: filteredRootSessions,
    visibleSessionCount,
    totalSessionCount: sessions.length,
  };
}

export interface FolderOption {
  id: string;
  label: string;
}

/** Flattened, indented folder list for the session dialog's folder picker. */
export function buildFolderOptions(folders: SessionFolder[]): FolderOption[] {
  const options: FolderOption[] = [];

  const visit = (parentId: string | null, depth: number) => {
    for (const folder of folders.filter((item) => item.parentId === parentId).sort(compareByName)) {
      options.push({ id: folder.id, label: `${'\u00A0\u00A0'.repeat(depth)}${folder.name}` });
      visit(folder.id, depth + 1);
    }
  };

  visit(null, 0);
  return options;
}
