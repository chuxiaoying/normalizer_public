class Item { boolean enabled; }
class Entry {
    static boolean run(Item[] items) {
        if (items.length == 0) return false;
        return items[0].enabled;
    }
}
