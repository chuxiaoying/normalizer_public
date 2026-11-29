interface BaseRate {
    default int apply(int units) { return units + 5; }
}
interface ExtendedRate extends BaseRate {
    default long apply(long units) { return 2 * units + 11; }
}
class DeliveryRate implements ExtendedRate {}
class Billing {
    static long chargeClosed(boolean expedited) {
        ExtendedRate rates = new DeliveryRate();
        return expedited ? rates.apply(3L) : rates.apply(3);
    }
}
