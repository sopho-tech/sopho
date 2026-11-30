import { useCallback } from "react";
import { useStore } from "src/store";
import { ConnectionsTable } from "src/components/Connection/ConnectionsTable/ConnectionsTable";
import { ConnectionDetail } from "src/components/Connection/ConnectionDetail/ConnectionDetail";
import { ConnectionDetailsPageStateEnum } from "src/components/Connection/dto";
import { Button } from "src/components/design-system/Button/Button";
import { Flex } from "src/components/design-system/Flex/Flex";
import { useNavigate } from "react-router";
import { APP_ROUTES } from "src/constants/app_routes";
import { useTenantPath } from "src/utils/tenant";
import { useTenantPermission } from "src/api/tenant/queries";
import { PERMISSIONS } from "src/constants/permissions";
import { PageHeader } from "src/components/design-system/PageHeader";

export function Connections() {
  const navigate = useNavigate();
  const toTenantPath = useTenantPath();
  const canCreateConnection = useTenantPermission(
    PERMISSIONS.CONNECTION_CREATE,
  );
  const connectionDetailsPageState = useStore(
    (state) => state.connection.connectionDetailsPageState,
  );
  const setConnectionDetailsPageState = useStore(
    (state) => state.connection.setConnectionDetailsPageState,
  );

  const handleNewClick = useCallback(() => {
    setConnectionDetailsPageState(ConnectionDetailsPageStateEnum.NEW);
    void navigate(toTenantPath(APP_ROUTES.CONNECTION_NEW));
  }, [setConnectionDetailsPageState, navigate, toTenantPath]);

  return (
    <Flex direction="column" flex="grow" gap="lg" overflow="hidden">
      <PageHeader
        headingLevel={2}
        title="Connections"
        description="Manage data sources."
        actions={
          canCreateConnection && (
            <Button
              label="New"
              leadingIconName="add"
              backgroundColor="accent"
              shape="rectangle"
              size="md"
              onClick={handleNewClick}
            />
          )
        }
      />
      {connectionDetailsPageState === ConnectionDetailsPageStateEnum.DETAIL && (
        <ConnectionDetail />
      )}
      <ConnectionsTable />
    </Flex>
  );
}
