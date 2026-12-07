class Page<T> {}
interface Left<T> {
    default int quote(Page<T>[] rows) { return 1; }
}
interface Right {
    default int quote(Page<String>[] rows) { return 2; }
}
class Tariff implements Left<String>, Right {}
class Billing {
    static int chargeClosed(int amount) { return amount; }
}
