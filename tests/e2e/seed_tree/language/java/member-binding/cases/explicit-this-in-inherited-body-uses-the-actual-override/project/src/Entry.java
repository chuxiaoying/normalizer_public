class Parent {
    public int total(int quantity) { return this.price(quantity); }
    public int price(int quantity) { return quantity + 3; }
}
class Counter extends Parent {
    public int price(int quantity) { return quantity + 20; }
}
class Entry {
    static int run(int quantity) { return new Counter().total(quantity); }
}
