class Eligibility { static boolean eligible(boolean permit, boolean notified, boolean funded) { return permit & ((notified | funded) & (notified | !funded)); } }
