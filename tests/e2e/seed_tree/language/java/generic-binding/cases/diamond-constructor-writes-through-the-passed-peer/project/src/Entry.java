class Product<T> {
    T value;
    Product(T value) { this.value = value; }
    Product(T next, Product<T> prior) {
        prior.value = next;
        this.value = next;
    }
}

class Entry {
    static String run(String next) {
        var prior = new Product<>("old");
        var alias = prior;
        var result = new Product<>(next, prior);
        result.value = "newest";
        return alias.value + "/" + result.value;
    }
}
