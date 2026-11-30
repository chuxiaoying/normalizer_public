package app;
interface Pricing { int total(int quantity); }
class Checkout {
    static <Tariff> int calculate(Tariff tariff, int quantity) {
        Pricing price = tariff::quote;
        return price.total(quantity);
    }
}
