class CanonicalChecks {
  static boolean approved(double weight, double volume) {
    return (weight > 0.25 && volume > 0.25) && (weight > 0.5 && volume > 0.75);
  }
}
