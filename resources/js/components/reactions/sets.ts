export interface SetCard {
    id: number;
    version: number;
    name: string;
    section: string;
    postTypes: string[];
    multiple: boolean;
    neutral: string | null;
    published: boolean;
    closed: boolean;
}
