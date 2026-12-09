class Item {
    boolean enabled;
}

class Entry {
    static boolean run(Item[] items) {
        if (0 < items.length) return items[0].enabled;
        return false;
    }
}
