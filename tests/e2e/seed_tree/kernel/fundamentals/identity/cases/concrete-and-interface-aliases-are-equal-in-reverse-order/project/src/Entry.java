interface Priced { int price(); }
class Item implements Priced {
    public int price() { return 1; }
}
class Entry {
    static boolean run() {
        Item item = new Item();
        Priced priced = item;
        return item == priced;
    }
}
