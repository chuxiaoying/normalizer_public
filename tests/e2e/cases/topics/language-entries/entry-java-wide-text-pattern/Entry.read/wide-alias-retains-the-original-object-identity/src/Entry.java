class Entry {
    static boolean read() {
        Item item = new Item();
        Object alias = item;
        return alias == item;
    }
}

class Item {}
