import { useEffect, useState } from 'react';
import { MobileDetection } from '../types';

const readSize = () => ({ width: window.innerWidth, height: window.innerHeight });

// The same breakpoints as the website: a short landscape window or a narrow
// portrait one gets the phone layout, anything else the table layout.
export function useMobileDetection(): MobileDetection {
  const [{ width, height }, setSize] = useState(readSize);

  useEffect(() => {
    const onResize = () => setSize(readSize());
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);

  return {
    isMobileLandscape: height < 500 && width > height,
    isMobilePortrait: width < 768 && height > width,
    isLandscape: width > height,
  };
}
