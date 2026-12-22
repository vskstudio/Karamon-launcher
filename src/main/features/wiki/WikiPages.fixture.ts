import fs from 'fs';
import path from 'path';

const page = (name: string): string => fs.readFileSync(path.join(import.meta.dirname, 'fixtures', name), 'utf8');

export const WIKI_HOME_HTML = page('home.html');
export const WIKI_ARTICLE_HTML = page('article.html');
