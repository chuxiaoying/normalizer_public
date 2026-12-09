class Base {}
class Product<T> extends Base {
  final int points;
  final T value;
  Product(T value, int points) { this.value = value; this.points = points; }
}
class Entry {
  static int grade(String value) { return 11; }
  static int grade(Object value) { return 23; }
  static int run(String value, int points) {
    var product = new Product<>(value, points + 1);
    return product.points + grade(product.value);
  }
}
