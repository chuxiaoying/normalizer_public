class HelloWorld {
    static int addOne(int value) {
        var box = new LocalBox(value);
        return box.amount;
    }
}
class LocalBox {
    int amount;
    LocalBox(int value) { this.amount = value; }
}
