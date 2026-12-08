class Item { int priority; }
class Entry {
    static int run(Item[] requests) {
        Item[] ranked;
        /* @normalizer-ir ranked = from requests as r order by r.priority yield { priority: r.priority } */
        return ranked.length > 1 ? ranked[1].priority : 0;
    }
}
