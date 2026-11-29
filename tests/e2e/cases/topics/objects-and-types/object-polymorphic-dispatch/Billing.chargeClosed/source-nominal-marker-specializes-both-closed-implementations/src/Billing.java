class TariffMarker {}
interface Fee<T> { int apply(int value); }
class FixedFee implements Fee<TariffMarker> { public int apply(int value) { return value - 1; } }
class RateFee implements Fee<TariffMarker> { public int apply(int value) { return value / 2; } }
class ScaledFee implements Fee<TariffMarker> { public int apply(int value) { return value * 2; } }
class Billing {
    static int charge(Fee<TariffMarker> fee, int value) { return fee.apply(value); }

    static int chargeClosed(boolean fixed, int value) {
        Fee<TariffMarker> fee = fixed ? new FixedFee() : new ScaledFee();
        return fee.apply(value);
    }
}
