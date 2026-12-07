class SharedDesk {
    public int price(int items) {
        return items + 3;
    }
}
class Counter extends SharedDesk {}
class Entry {
    static int run(int items) {
        return new Counter().price(items);
    }
}
