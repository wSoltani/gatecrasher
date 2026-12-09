import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createHashRouter, Navigate, RouterProvider } from "react-router";

import { AppProvider, useApp } from "@/app/context";
import { Shell } from "@/app/Shell";
import { Toaster } from "@/components/ui/toast";
import { ActivityScreen } from "@/screens/activity/ActivityScreen";
import { ChecksScreen } from "@/screens/checks/ChecksScreen";
import { GetModsScreen } from "@/screens/get/GetModsScreen";
import { KitScreen } from "@/screens/kit/KitScreen";
import { ModsScreen } from "@/screens/mods/ModsScreen";
import { ProfilesScreen } from "@/screens/profiles/ProfilesScreen";
import { SettingsScreen } from "@/screens/settings/SettingsScreen";
import { SetupScreen } from "@/screens/setup/SetupScreen";

const queryClient = new QueryClient({
  defaultOptions: { queries: { retry: false, refetchOnWindowFocus: false } },
});

function Gate() {
  const { settings, game } = useApp();
  return settings.setupDone && game ? <Shell /> : <Navigate to="/setup" replace />;
}

const router = createHashRouter([
  { path: "/setup", element: <SetupScreen /> },
  ...(import.meta.env.DEV ? [{ path: "/kit", element: <KitScreen /> }] : []),
  {
    element: <Gate />,
    children: [
      { path: "/mods", element: <ModsScreen /> },
      { path: "/get/:tab?", element: <GetModsScreen /> },
      { path: "/profiles", element: <ProfilesScreen /> },
      { path: "/checks", element: <ChecksScreen /> },
      { path: "/activity", element: <ActivityScreen /> },
      { path: "/settings/:section?", element: <SettingsScreen /> },
      { path: "*", element: <Navigate to="/mods" replace /> },
    ],
  },
]);

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <AppProvider>
        <RouterProvider router={router} />
      </AppProvider>
      <Toaster />
    </QueryClientProvider>
  );
}
