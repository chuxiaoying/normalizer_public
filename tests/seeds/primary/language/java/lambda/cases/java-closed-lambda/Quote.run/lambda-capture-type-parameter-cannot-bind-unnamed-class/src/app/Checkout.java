package app;
interface Pricing { int total(int quantity); }
class Checkout {
    static <Tariff> int calculate(Tariff tariff, int quantity) {
        Pricing price = item->tariff.quote(item);
        return price.total(quantity);
    }
}
