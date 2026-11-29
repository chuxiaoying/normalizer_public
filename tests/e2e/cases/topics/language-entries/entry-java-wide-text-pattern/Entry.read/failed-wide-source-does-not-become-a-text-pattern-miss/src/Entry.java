class Entry {
    static boolean read(int[] values) {
        return load(values) instanceof String;
    }

    static Object load(int[] values) {
        return new Item(values[-1]);
    }
}

class Item {
    final int key;
    Item(int key) { this.key = key; }
}
