import type { ProjectTemplate, SavedProject, SavedTemplate } from "./projectTypes";

type SnapshotPartShape = {
  dimensions: { width: number; height: number; depth: number };
  addedParts: unknown[];
  deletedIds: string[];
};

const builtInCatalog = [
  ["single-shelf", "project-1784709260529", "Single-tier shelf", "单层开放置物架", "Open shelf with one tier"],
  ["double-shelf", "project-1784879755949", "Two-tier shelf", "双层开放置物架", "Open shelf with two tiers"],
  ["pegboard", "project-1784776783692", "Pegboard stand", "带洞洞板的支架", "Frame with a pegboard panel"],
  ["display-shelf", "project-1784804315711", "Display shelf", "手办及小物件展示架", "Stand for small figures and collectibles"],
] as const;

export function builtInTemplateDefinitions<TSnapshot extends SnapshotPartShape>(
  projects: readonly SavedProject<TSnapshot>[],
): ProjectTemplate<TSnapshot>[] {
  return builtInCatalog.map(([id, projectId, englishName, zh, en]) => {
    const project = projects.find((item) => item.id === projectId);
    if (!project || !Array.isArray(project.snapshot.addedParts) || !Array.isArray(project.snapshot.deletedIds)) {
      throw new Error(`Missing or invalid built-in template: ${id}`);
    }
    return {
      id: `builtin-${id}`,
      name: { zh: project.name, en: englishName },
      description: { zh, en },
      dimensions: project.snapshot.dimensions,
      deletedPartIds: project.snapshot.deletedIds,
      snapshot: project.snapshot,
    };
  });
}

export function savedTemplateDefinition<TSnapshot extends SnapshotPartShape>(
  template: SavedTemplate<TSnapshot>,
  builtInPartCount: number,
): ProjectTemplate<TSnapshot> {
  const visiblePartCount = builtInPartCount + template.snapshot.addedParts.length - template.snapshot.deletedIds.length;
  return {
    id: template.id,
    name: { zh: template.name, en: template.name },
    description: {
      zh: `我的模板 · 保存于 ${new Date(template.updatedAt).toLocaleDateString("zh-CN")} · ${visiblePartCount} 个组件`,
      en: `MY TEMPLATE · SAVED ${new Date(template.updatedAt).toLocaleDateString("en-US")} · ${visiblePartCount} PARTS`,
    },
    dimensions: template.snapshot.dimensions,
    deletedPartIds: template.snapshot.deletedIds,
    snapshot: template.snapshot,
    custom: true,
    updatedAt: template.updatedAt,
  };
}
