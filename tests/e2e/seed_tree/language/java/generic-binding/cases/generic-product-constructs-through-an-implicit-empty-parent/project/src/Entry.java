class Base {}
class Product<T> extends Base {
    final T value;
    Product(T value) { this.value = value; }
}
class Entry {
    static int run(String value, int score) {
        var product = new Product<>(value);
        return score;
    }
}
