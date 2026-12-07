interface FrontDesk { default int price(int items) { return items + 10; } }
interface BackDesk { default int price(int items) { return items + 20; } }
class SharedDesk {
    public int price(int items) {
        return items + 3;
    }
}
class Counter extends SharedDesk implements FrontDesk, BackDesk {}
class Entry {
    static int run(int items) {
        FrontDesk desk = new Counter(); return desk.price(items);
    }
}
